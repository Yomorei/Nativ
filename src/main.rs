use nativ::{gpu::Gpu, queue::Queue};
use object::{Object, ObjectSection};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);

    if let Some(command) = args.next() {
        if command != "inspect" {
            return Err("Unknown command".into());
        }

        let path = args.next().ok_or("Missing executable path")?;

        if args.next().is_some() {
            return Err("Unexpected arguments".into());
        }

        return inspect(std::path::Path::new(&path));
    }
    let gpu = Gpu::new()?;

    println!("Adapter: {}", gpu.name);
    println!("Dedicated VRAM: {} MiB", gpu.memory / 1024 / 1024);
    println!("Direct3D 12: initialized");
    println!("Raytracing tier: {}", gpu.raytracing_tier()?);

    let _queue = Queue::new(&gpu.device)?;
    println!("Direct3D 12 queue: initialized");

    Ok(())
}

fn inspect(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read(path)?;
    let image = nativ::pe::parse(&data)?;

    println!("File: {}", path.display());
    println!("Architecture: {:?}", image.architecture());
    println!("Image base: {:#018x}", image.relative_address_base());
    println!("Entry point: {:#018x}", image.entry());

    println!("\nSections:");

    for section in image.sections() {
        use object::SectionFlags;
        use object::pe::{IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE};

        let SectionFlags::Coff { characteristics } = section.flags() else {
            return Err("Unexpected section format".into());
        };

        let read = if characteristics.contains(IMAGE_SCN_MEM_READ) {
            'R'
        } else {
            '-'
        };

        let write = if characteristics.contains(IMAGE_SCN_MEM_WRITE) {
            'W'
        } else {
            '-'
        };

        let execute = if characteristics.contains(IMAGE_SCN_MEM_EXECUTE) {
            'X'
        } else {
            '-'
        };

        println!(
            "  {:<12} {:#018x}  {}{}{}  {} bytes",
            section.name()?,
            section.address(),
            read,
            write,
            execute,
            section.size(),
        );
    }

    println!("\nImported libraries:");

    for library in image.import_libraries()? {
        let library = library?;
        println!("  {}", String::from_utf8_lossy(library.name()));
    }

    println!("\nImported functions:");

    let mut count = 0;

    for import in image.imports()? {
        use object::read::NameOrOrdinal;

        let import = import?;
        let library = String::from_utf8_lossy(import.library());

        match import.name() {
            NameOrOrdinal::Name(name) => {
                println!("  {library}!{}", String::from_utf8_lossy(name));
            }
            NameOrOrdinal::Ordinal(ordinal) => {
                println!("  {library}!#{ordinal}");
            }
        }

        count += 1;
    }

    println!("\nImported symbols: {count}");

    Ok(())
}
