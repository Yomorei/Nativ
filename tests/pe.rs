use nativ::pe;
use object::{Architecture, Object, ObjectKind};

#[test]
fn parse_executable() {
    let data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();
    let image = pe::parse(&data).unwrap();

    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert!(image.entry() > image.relative_address_base());
    assert!(image.sections().count() > 0);
}

#[test]
fn reject_empty_input() {
    assert!(pe::parse(&[]).is_err());
}

#[test]
fn reject_invalid_input() {
    assert!(pe::parse(b"invalid executable").is_err());
}

#[test]
fn reject_truncated_header() {
    assert!(pe::parse(b"MZ").is_err());
}

#[test]
fn reject_truncated_section() {
    use object::endian::LittleEndian as LE;

    let mut data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let end = {
        let image = pe::parse(&data).unwrap();

        image
            .sections()
            .filter_map(|section| {
                let raw = section.pe_section();
                let size = raw.size_of_raw_data.get(LE) as usize;

                if size == 0 {
                    return None;
                }

                Some(raw.pointer_to_raw_data.get(LE) as usize + size)
            })
            .max()
            .unwrap()
    };

    data.truncate(end - 1);

    assert!(pe::parse(&data).is_err());
}

#[test]
fn reject_missing_entry_point() {
    let mut data = std::fs::read(env!("CARGO_BIN_EXE_nativ-cli")).unwrap();

    let nt_offset = u32::from_le_bytes(data[0x3c..0x40].try_into().unwrap()) as usize;

    let entry_offset = nt_offset + 4 + 20 + 16;

    data[entry_offset..entry_offset + 4].fill(0);

    assert!(pe::parse(&data).is_err());
}
