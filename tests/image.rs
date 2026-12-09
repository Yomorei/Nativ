use nativ::pe::{parse, prepare_image};

use object::{Object, endian::LittleEndian as LE, pe::IMAGE_REL_BASED_DIR64};

const LIMIT: usize = 64 * 1024 * 1024;

#[test]
fn prepare_preferred_image() {
    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let preferred = image.relative_address_base();

    let prepared = prepare_image(&data, preferred, LIMIT).unwrap();

    assert_eq!(prepared.base, preferred);
    assert_eq!(prepared.relocations, 0);
    assert_eq!(u64::from(prepared.entry_rva), image.entry() - preferred,);

    let header = &image.nt_headers().optional_header;

    assert_eq!(prepared.bytes.len(), header.size_of_image.get(LE) as usize,);

    for section in image.sections() {
        let raw = section.pe_section();
        let start = raw.virtual_address.get(LE) as usize;
        let virtual_size = raw.virtual_size.get(LE) as usize;
        let size = raw.size_of_raw_data.get(LE) as usize;
        let offset = raw.pointer_to_raw_data.get(LE) as usize;

        if size != 0 {
            assert_eq!(
                &prepared.bytes[start..start + size],
                &data[offset..offset + size],
            );
        }

        if virtual_size > size {
            assert!(
                prepared.bytes[start + size..start + virtual_size]
                    .iter()
                    .all(|&byte| byte == 0)
            );
        }
    }
}

#[test]
fn prepare_relocated_image() {
    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let preferred = image.relative_address_base();

    let original = prepare_image(&data, preferred, LIMIT).unwrap();

    for base in [preferred - 0x10000, preferred + 0x10000] {
        let prepared = prepare_image(&data, base, LIMIT).unwrap();

        let mut blocks = image
            .data_directories()
            .relocation_blocks(data.as_slice(), &image.section_table())
            .unwrap()
            .unwrap();

        let mut checked = 0;

        while let Some(block) = blocks.next().unwrap() {
            for relocation in block {
                if relocation.typ != IMAGE_REL_BASED_DIR64 {
                    continue;
                }

                let offset = relocation.virtual_address as usize;

                let before =
                    u64::from_le_bytes(original.bytes[offset..offset + 8].try_into().unwrap());

                let after =
                    u64::from_le_bytes(prepared.bytes[offset..offset + 8].try_into().unwrap());

                assert_eq!(after, before.wrapping_add(base.wrapping_sub(preferred)),);

                checked += 1;
            }
        }

        assert!(checked > 0);
        assert_eq!(prepared.relocations, checked);

        println!(
            "Image base: {preferred:#018x} -> {base:#018x} | \
             Verified relocations: {checked}"
        );
    }
}

#[test]
fn reject_invalid_image_preparation() {
    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let preferred = image.relative_address_base();

    assert!(prepare_image(&data, preferred, 1).is_err());
    assert!(prepare_image(&data, 0, LIMIT).is_err());
    assert!(prepare_image(&data, preferred + 1, LIMIT).is_err());
    assert!(prepare_image(&[], preferred, LIMIT).is_err());
}

#[test]
fn reject_malformed_relocations() {
    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let base = image.relative_address_base() + 0x10000;

    let section = image
        .sections()
        .find(|section| &section.pe_section().name == b".reloc\0\0")
        .expect("Missing relocation section");

    let raw = section.pe_section();
    let offset = raw.pointer_to_raw_data.get(LE) as usize;

    let block_size = u32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap()) as usize;

    assert!(block_size >= 12);

    for size in [7u32, u32::MAX] {
        let mut invalid = data.clone();

        invalid[offset + 4..offset + 8].copy_from_slice(&size.to_le_bytes());

        assert!(prepare_image(&invalid, base, LIMIT).is_err());
    }

    for page in [1u32, 0xffff_f000] {
        let mut invalid = data.clone();

        invalid[offset..offset + 4].copy_from_slice(&page.to_le_bytes());

        assert!(prepare_image(&invalid, base, LIMIT).is_err());
    }

    let entries = &data[offset + 8..offset + block_size];

    let index = entries
        .as_chunks::<2>()
        .0
        .iter()
        .position(|entry| u16::from_le_bytes(*entry) >> 12 == 10)
        .expect("Missing DIR64 relocation");

    let position = offset + 8 + index * 2;

    let entry = u16::from_le_bytes(data[position..position + 2].try_into().unwrap());

    let mut unsupported = data.clone();

    unsupported[position..position + 2].copy_from_slice(&((entry & 0x0fff) | 0xf000).to_le_bytes());

    assert!(prepare_image(&unsupported, base, LIMIT).is_err());

    let mut duplicate = data.clone();
    let other = offset + 8 + if index == 0 { 2 } else { 0 };

    duplicate[other..other + 2].copy_from_slice(&entry.to_le_bytes());

    assert!(prepare_image(&duplicate, base, LIMIT).is_err());
}

#[test]
fn validate_protection_plan() {
    use nativ::pe::{ImageAccess, protection_plan};
    use object::pe::{IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE};

    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let header = &image.nt_headers().optional_header;
    let size = header.size_of_image.get(LE) as usize;
    let page = nativ::memory::page_size();

    let plan = protection_plan(&data).unwrap();

    let mut cursor = 0;

    for region in &plan {
        assert_eq!(region.range.start, cursor);
        assert!(region.range.start < region.range.end);
        assert!(region.range.start.is_multiple_of(page));
        assert!(region.range.end.is_multiple_of(page));
        assert!(!(region.access.write && region.access.execute));

        cursor = region.range.end;

        println!(
            "{:#010x}..{:#010x} | {}{}{}",
            region.range.start,
            region.range.end,
            if region.access.read { 'R' } else { '-' },
            if region.access.write { 'W' } else { '-' },
            if region.access.execute { 'X' } else { '-' },
        );
    }

    assert_eq!(cursor, size);

    assert_eq!(
        plan[0].access,
        ImageAccess {
            read: true,
            write: false,
            execute: false,
        },
    );

    for section in image.sections() {
        let raw = section.pe_section();

        let start = raw.virtual_address.get(LE) as usize;
        let extent = raw.virtual_size.get(LE).max(raw.size_of_raw_data.get(LE)) as usize;

        if extent == 0 {
            continue;
        }

        let region = plan
            .iter()
            .find(|region| region.range.contains(&start))
            .unwrap();

        let flags = raw.characteristics.get(LE);

        assert!(region.range.end >= start + extent);
        assert_eq!(region.access.read, flags.contains(IMAGE_SCN_MEM_READ),);
        assert_eq!(region.access.write, flags.contains(IMAGE_SCN_MEM_WRITE),);
        assert_eq!(region.access.execute, flags.contains(IMAGE_SCN_MEM_EXECUTE),);
    }

    let entry = header.address_of_entry_point.get(LE) as usize;

    assert!(plan.iter().any(|region| {
        region.range.contains(&entry) && region.access.execute && !region.access.write
    }));
}

#[test]
fn reject_invalid_protection_image() {
    assert!(nativ::pe::protection_plan(&[]).is_err());
    assert!(nativ::pe::protection_plan(&[0; 64]).is_err());
}

#[test]
fn verify_mapped_image_protection() {
    use nativ::pe::{ProtectedImage, protection_plan};
    use windows::Win32::System::Memory::{
        PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    };

    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let plan = protection_plan(&data).unwrap();
    let mapped = ProtectedImage::new(&data, LIMIT).unwrap();

    assert_ne!(mapped.base(), 0);
    assert!(mapped.base().is_multiple_of(65536));

    let page = nativ::memory::page_size();
    let mut checked = 0;

    for region in &plan {
        let access = region.access;

        let expected = if access.execute {
            assert!(!access.write);

            if access.read {
                PAGE_EXECUTE_READ
            } else {
                PAGE_EXECUTE
            }
        } else if access.write {
            PAGE_READWRITE
        } else if access.read {
            PAGE_READONLY
        } else {
            PAGE_NOACCESS
        };

        for offset in region.range.clone().step_by(page) {
            assert_eq!(mapped.protection_at(offset).unwrap(), expected,);

            checked += 1;
        }
    }

    let size = plan.last().unwrap().range.end;

    assert_eq!(checked * page, size);
    assert!(mapped.protection_at(size).is_err());

    println!(
        "Mapped image: {:#018x} | Verified pages: {checked}",
        mapped.base(),
    );
}

#[test]
fn reject_invalid_mapping() {
    use nativ::pe::ProtectedImage;

    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    assert!(ProtectedImage::new(&data, 1).is_err());
    assert!(ProtectedImage::new(&[], LIMIT).is_err());
}

#[test]
fn verify_mapped_image_contents() {
    use nativ::pe::{ProtectedImage, protection_plan};

    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let mapped = ProtectedImage::new(&data, LIMIT).unwrap();

    let expected = prepare_image(&data, mapped.base(), LIMIT).unwrap();

    let plan = protection_plan(&data).unwrap();

    let mut checked = 0;

    for region in plan {
        let start = region.range.start;
        let length = region.range.len();

        if region.access.read || region.access.write {
            let actual = mapped.read_region(start, length).unwrap();

            assert_eq!(actual, &expected.bytes[region.range],);

            checked += length;
        } else {
            assert!(mapped.read_region(start, length).is_err());
        }
    }

    assert!(checked > 0);

    let size = expected.bytes.len();

    assert!(mapped.read_region(size, 1).is_err());
    assert!(mapped.read_region(usize::MAX, 1).is_err());
    assert!(mapped.read_region(1, usize::MAX).is_err());
    assert!(mapped.read_region(size, 0).unwrap().is_empty());

    println!("Mapped image integrity: {checked} bytes verified");
}

#[test]
fn verify_import_slots() {
    use nativ::pe::{ImportSymbol, import_slots};
    use object::read::{ImportFlags, NameOrOrdinal};

    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let image = parse(&data).unwrap();
    let slots = import_slots(&data).unwrap();

    let mut expected = Vec::new();

    for import in image.imports().unwrap() {
        let import = import.unwrap();

        if matches!(import.flags(), ImportFlags::Pe { delay: true }) {
            continue;
        }

        let library = std::str::from_utf8(import.library()).unwrap();

        let symbol = match import.name() {
            NameOrOrdinal::Name(name) => {
                ImportSymbol::Name(std::str::from_utf8(name).unwrap().to_owned())
            }
            NameOrOrdinal::Ordinal(ordinal) => ImportSymbol::Ordinal(ordinal),
        };

        expected.push((library, symbol));
    }

    assert!(!slots.is_empty());
    assert_eq!(slots.len(), expected.len());

    let prepared = prepare_image(&data, image.relative_address_base(), LIMIT).unwrap();

    for (slot, (library, symbol)) in slots.iter().zip(expected) {
        assert_eq!(slot.library, library);
        assert_eq!(slot.symbol, symbol);
        assert!(slot.rva.is_multiple_of(8));

        let offset = slot.rva as usize;

        let value = u64::from_le_bytes(prepared.bytes[offset..offset + 8].try_into().unwrap());

        assert_ne!(value, 0);
    }

    println!("Verified ordinary import slots: {}", slots.len());
}

#[test]
fn reject_invalid_import_inventory() {
    assert!(nativ::pe::import_slots(&[]).is_err());
    assert!(nativ::pe::import_slots(&[0; 64]).is_err());
}
