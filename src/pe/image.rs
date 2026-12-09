use std::{error::Error, ops::Range};

use object::{
    Object,
    endian::LittleEndian as LE,
    pe::{IMAGE_REL_BASED_ABSOLUTE, IMAGE_REL_BASED_DIR64},
};

pub struct PreparedImage {
    pub bytes: Vec<u8>,
    pub base: u64,
    pub entry_rva: u32,
    pub relocations: usize,
}

pub fn prepare_image(
    data: &[u8],
    base: u64,
    maximum_size: usize,
) -> Result<PreparedImage, Box<dyn Error>> {
    let image = super::parse(data)?;
    let header = &image.nt_headers().optional_header;

    let size = header.size_of_image.get(LE) as usize;

    if size > maximum_size {
        return Err("Image exceeds configured memory limit".into());
    }

    validate_base(base, size)?;

    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size)?;
    bytes.resize(size, 0);

    let relocations = populate_zeroed_image(data, &image, base, &mut bytes)?;

    Ok(PreparedImage {
        bytes,
        base,
        entry_rva: header.address_of_entry_point.get(LE),
        relocations,
    })
}

pub(super) fn validate_base(base: u64, size: usize) -> Result<(), Box<dyn Error>> {
    if base == 0 || !base.is_multiple_of(65536) || base.checked_add(size as u64).is_none() {
        return Err("Invalid image base".into());
    }

    Ok(())
}

pub(super) fn populate_zeroed_image<'data>(
    data: &'data [u8],
    image: &object::read::pe::PeFile64<'data>,
    base: u64,
    bytes: &mut [u8],
) -> Result<usize, Box<dyn Error>> {
    let header = &image.nt_headers().optional_header;
    let headers = header.size_of_headers.get(LE) as usize;
    let preferred = image.relative_address_base();

    if bytes.len() != header.size_of_image.get(LE) as usize {
        return Err("Invalid image buffer size".into());
    }

    bytes[..headers].copy_from_slice(&data[..headers]);

    let mut ranges: Vec<Range<usize>> = Vec::new();
    ranges.push(0..headers);

    for section in image.sections() {
        let raw = section.pe_section();

        let start = raw.virtual_address.get(LE) as usize;
        let virtual_size = raw.virtual_size.get(LE) as usize;
        let raw_size = raw.size_of_raw_data.get(LE) as usize;
        let offset = raw.pointer_to_raw_data.get(LE) as usize;

        let extent = virtual_size.max(raw_size);

        if extent == 0 {
            continue;
        }

        ranges.push(start..start + extent);

        if raw_size != 0 {
            bytes[start..start + raw_size].copy_from_slice(&data[offset..offset + raw_size]);
        }
    }

    let mut targets = Vec::new();

    if base != preferred {
        let mut blocks = image
            .data_directories()
            .relocation_blocks(data, &image.section_table())?
            .ok_or("Image has no base relocation directory")?;

        while let Some(block) = blocks.next()? {
            if !block.virtual_address().is_multiple_of(4096) {
                return Err("Invalid relocation page alignment".into());
            }

            if block.virtual_address() as usize >= bytes.len() {
                return Err("Relocation page outside mapped image".into());
            }

            for relocation in block {
                match relocation.typ {
                    IMAGE_REL_BASED_ABSOLUTE => continue,
                    IMAGE_REL_BASED_DIR64 => {}
                    _ => {
                        return Err(
                            format!("Unsupported relocation type: {:?}", relocation.typ,).into(),
                        );
                    }
                }

                let offset = relocation.virtual_address as usize;

                if !ranges
                    .iter()
                    .any(|range| offset >= range.start && offset + 8 <= range.end)
                {
                    return Err(format!("Relocation outside mapped image: {offset:#x}").into());
                }

                targets.push(offset);
            }
        }

        targets.sort_unstable();

        if targets.windows(2).any(|pair| pair[0] + 8 > pair[1]) {
            return Err("Overlapping relocation targets".into());
        }

        let delta = base.wrapping_sub(preferred);

        for &offset in &targets {
            let field = &mut bytes[offset..offset + 8];
            let value = u64::from_le_bytes(field.try_into()?);

            field.copy_from_slice(&value.wrapping_add(delta).to_le_bytes());
        }
    }

    Ok(targets.len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageAccess {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

#[derive(Debug)]
pub struct ImageRegion {
    pub range: Range<usize>,
    pub access: ImageAccess,
}

pub fn protection_plan(data: &[u8]) -> Result<Vec<ImageRegion>, Box<dyn Error>> {
    use object::pe::{IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE};

    let image = super::parse(data)?;
    let header = &image.nt_headers().optional_header;
    let page = crate::memory::page_size();

    let size = header.size_of_image.get(LE) as usize;
    let headers = header.size_of_headers.get(LE) as usize;
    let alignment = header.section_alignment.get(LE) as usize;

    if !alignment.is_multiple_of(page) || !size.is_multiple_of(page) {
        return Err("Unsupported image page alignment".into());
    }

    let header_end = headers
        .checked_next_multiple_of(page)
        .ok_or("Header alignment overflow")?;

    let mut regions = vec![ImageRegion {
        range: 0..header_end,
        access: ImageAccess {
            read: true,
            write: false,
            execute: false,
        },
    }];

    for section in image.sections() {
        let raw = section.pe_section();

        let start = raw.virtual_address.get(LE) as usize;
        let extent = raw.virtual_size.get(LE).max(raw.size_of_raw_data.get(LE)) as usize;

        if extent == 0 {
            continue;
        }

        let end = start
            .checked_add(extent)
            .and_then(|end| end.checked_next_multiple_of(page))
            .ok_or("Section alignment overflow")?;

        if !start.is_multiple_of(page) || end > size {
            return Err("Invalid section page range".into());
        }

        let flags = raw.characteristics.get(LE);

        let access = ImageAccess {
            read: flags.contains(IMAGE_SCN_MEM_READ),
            write: flags.contains(IMAGE_SCN_MEM_WRITE),
            execute: flags.contains(IMAGE_SCN_MEM_EXECUTE),
        };

        if access.write && access.execute {
            return Err("Writable executable section rejected".into());
        }

        regions.push(ImageRegion {
            range: start..end,
            access,
        });
    }

    regions.sort_unstable_by_key(|region| region.range.start);

    let inaccessible = ImageAccess {
        read: false,
        write: false,
        execute: false,
    };

    let mut plan = Vec::new();
    let mut cursor = 0;

    for region in regions {
        if region.range.start < cursor || region.range.end > size {
            return Err("Overlapping or invalid protection regions".into());
        }

        if region.range.start > cursor {
            plan.push(ImageRegion {
                range: cursor..region.range.start,
                access: inaccessible,
            });
        }

        cursor = region.range.end;
        plan.push(region);
    }

    if cursor < size {
        plan.push(ImageRegion {
            range: cursor..size,
            access: inaccessible,
        });
    }

    Ok(plan)
}
