use std::{collections::HashSet, error::Error};

use object::{Object, endian::LittleEndian as LE, pe::ImageNtHeaders64, read::pe::Import};

#[derive(Debug, PartialEq, Eq)]
pub enum ImportSymbol {
    Name(String),
    Ordinal(u16),
}

#[derive(Debug)]
pub struct ImportSlot {
    pub library: String,
    pub symbol: ImportSymbol,
    pub rva: u32,
}

pub fn import_slots(data: &[u8]) -> Result<Vec<ImportSlot>, Box<dyn Error>> {
    let image = super::parse(data)?;

    let Some(table) = image
        .data_directories()
        .import_table(data, &image.section_table())?
    else {
        return Ok(Vec::new());
    };

    let mut descriptors = table.descriptors()?;
    let mut slots = Vec::new();
    let mut occupied = HashSet::new();

    let ranges: Vec<_> = image
        .sections()
        .map(|section| {
            let raw = section.pe_section();

            let start = u64::from(raw.virtual_address.get(LE));

            let size = u64::from(raw.size_of_raw_data.get(LE));

            start..start + size
        })
        .collect();

    while let Some(descriptor) = descriptors.next()? {
        let library = std::str::from_utf8(table.name(descriptor.name.get(LE))?)?;

        if library.is_empty() {
            return Err("Empty import library name".into());
        }

        let mut rva = descriptor.first_thunk.get(LE);
        let original = descriptor.original_first_thunk.get(LE);

        if rva == 0 || !rva.is_multiple_of(8) {
            return Err("Invalid import address table RVA".into());
        }

        let lookup = if original == 0 { rva } else { original };

        let mut thunks = table.thunks(lookup)?;

        while let Some(thunk) = thunks.next::<ImageNtHeaders64>()? {
            let start = u64::from(rva);

            if !ranges
                .iter()
                .any(|range| start >= range.start && start + 8 <= range.end)
            {
                return Err("Import slot outside file-backed sections".into());
            }

            if !occupied.insert(rva) {
                return Err("Duplicate import slot".into());
            }

            let symbol = match table.import::<ImageNtHeaders64>(thunk)? {
                Import::Name(_, name) => ImportSymbol::Name(std::str::from_utf8(name)?.to_owned()),
                Import::Ordinal(ordinal) => ImportSymbol::Ordinal(ordinal),
            };

            slots.push(ImportSlot {
                library: library.to_owned(),
                symbol,
                rva,
            });

            rva = rva.checked_add(8).ok_or("Import address table overflow")?;
        }
    }

    Ok(slots)
}
