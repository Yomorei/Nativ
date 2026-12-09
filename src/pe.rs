mod image;
mod imports;
mod mapping;

pub use imports::{ImportSlot, ImportSymbol, import_slots};

pub use mapping::ProtectedImage;

pub use image::{ImageAccess, ImageRegion, PreparedImage, prepare_image, protection_plan};

use std::io::{Error, ErrorKind, Result};

use object::read::pe::PeFile64;
use object::{Architecture, Object, ObjectKind};

pub fn parse(data: &[u8]) -> Result<PeFile64<'_>> {
    let image = PeFile64::parse(data).map_err(|error| Error::new(ErrorKind::InvalidData, error))?;

    if image.architecture() != Architecture::X86_64 {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "Unsupported executable architecture",
        ));
    }

    if image.kind() != ObjectKind::Executable {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "Expected a PE executable",
        ));
    }

    validate_layout(&image, data.len() as u64)?;

    Ok(image)
}

pub fn validate_layout(image: &PeFile64<'_>, file_size: u64) -> Result<()> {
    use object::endian::LittleEndian as LE;
    use object::pe::IMAGE_SCN_MEM_EXECUTE;

    let header = &image.nt_headers().optional_header;
    let image_size = u64::from(header.size_of_image.get(LE));
    let header_size = u64::from(header.size_of_headers.get(LE));
    let alignment = u64::from(header.section_alignment.get(LE));
    let entry = u64::from(header.address_of_entry_point.get(LE));

    if !alignment.is_power_of_two()
        || image_size == 0
        || !image_size.is_multiple_of(alignment)
        || header_size == 0
        || header_size > image_size
        || header_size > file_size
        || image
            .relative_address_base()
            .checked_add(image_size)
            .is_none()
    {
        return Err(Error::new(ErrorKind::InvalidData, "Invalid image layout"));
    }

    let mut ranges = Vec::new();
    let mut valid_entry = false;

    for section in image.sections() {
        let raw = section.pe_section();

        let start = u64::from(raw.virtual_address.get(LE));
        let size = u64::from(raw.virtual_size.get(LE));
        let offset = u64::from(raw.pointer_to_raw_data.get(LE));
        let raw_size = u64::from(raw.size_of_raw_data.get(LE));
        let flags = raw.characteristics.get(LE);

        if raw_size != 0 && (offset < header_size || offset + raw_size > file_size) {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Section data exceeds file boundaries",
            ));
        }

        if size == 0 && raw_size == 0 {
            continue;
        }

        let end = start + size.max(raw_size);

        if start < header_size || !start.is_multiple_of(alignment) || end > image_size {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Invalid virtual section range",
            ));
        }

        if flags.contains(IMAGE_SCN_MEM_EXECUTE)
            && entry >= start
            && entry < start + size.min(raw_size)
        {
            valid_entry = true;
        }

        ranges.push((start, end));
    }

    ranges.sort_unstable();

    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Overlapping virtual sections",
        ));
    }

    if entry == 0 || !valid_entry {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Entry point is outside executable section data",
        ));
    }

    Ok(())
}
