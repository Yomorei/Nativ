use nativ::{gpu::Gpu, queue::Queue};
use object::{Object, ObjectSection};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;

    let mut args = std::env::args_os().skip(1);
    let command = args.next().unwrap_or_else(|| "help".into());

    match command.to_str() {
        Some("help" | "--help" | "-h") => {
            reject_extra(&mut args)?;
            print_help();
        }
        Some("version" | "--version" | "-V") => {
            reject_extra(&mut args)?;
            println!("Nativ {}", release_version());
        }
        Some("doctor") => {
            reject_extra(&mut args)?;

            let gpu = Gpu::new()?;

            println!("Adapter: {}", gpu.name);
            println!("Dedicated VRAM: {} MiB", gpu.memory / 1024 / 1024);
            println!("Direct3D 12: initialized");
            println!("Raytracing tier: {}", gpu.raytracing_tier()?);

            let _queue = Queue::new(&gpu.device)?;
            println!("Direct3D 12 queue: initialized");
        }
        Some("modules") => {
            let pid = args.next().ok_or("Missing process ID")?;
            let pid = pid.to_str().ok_or("Invalid process ID")?.parse()?;
            let path = last_arg(&mut args, "Missing executable path")?;

            return inspect_modules(pid, Path::new(&path));
        }
        Some(command @ ("run-module" | "run-graphics-module")) => {
            let path = last_arg(&mut args, "Missing module path")?;
            let path = Path::new(&path);

            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
            {
                return Err("Expected a DLL module".into());
            }

            let status = if command == "run-module" {
                unsafe { nativ::runtime::run_module(path)? }
            } else {
                unsafe { nativ::graphics_host::run_graphics_module(path)? }
            };

            std::process::exit(status);
        }
        Some("translate-shader") => {
            let path = args.next().ok_or("Missing shader path")?;
            let register = last_arg(&mut args, "Missing output register")?;
            let register = register
                .to_str()
                .ok_or("Invalid output register")?
                .parse()?;

            return translate_shader(Path::new(&path), register);
        }
        Some("run-native") => {
            let path = args.next().ok_or("Missing executable path")?;
            let arguments: Vec<_> = args.collect();
            let status = nativ::runtime::run_native(Path::new(&path), &arguments)?;
            let code = status.code().ok_or("Missing process exit code")?;

            if code != 0 {
                let raw = code as u32;
                let name = match raw {
                    0xc000_0005 => Some("STATUS_ACCESS_VIOLATION"),
                    0xc000_001d => Some("STATUS_ILLEGAL_INSTRUCTION"),
                    0xc000_007b => Some("STATUS_INVALID_IMAGE_FORMAT"),
                    0xc000_0135 => Some("STATUS_DLL_NOT_FOUND"),
                    0xc000_0138 => Some("STATUS_ORDINAL_NOT_FOUND"),
                    0xc000_0139 => Some("STATUS_ENTRYPOINT_NOT_FOUND"),
                    0xc000_0142 => Some("STATUS_DLL_INIT_FAILED"),
                    _ => None,
                };

                if let Some(name) = name {
                    eprintln!("Process exit: 0x{raw:08X} ({name})");
                } else {
                    eprintln!("Process exit: 0x{raw:08X}");
                }
            }

            std::process::exit(code);
        }
        Some(
            command @ ("inspect" | "prepare-image" | "audit-imports" | "check-imports"
            | "check-app-imports"),
        ) => {
            let path = last_arg(&mut args, "Missing executable path")?;
            let path = Path::new(&path);

            return match command {
                "inspect" => inspect(path),
                "prepare-image" => prepare_image(path),
                "audit-imports" => audit_imports(path),
                _ => check_imports(path, command == "check-app-imports"),
            };
        }
        _ => return Err("Unknown command".into()),
    }

    Ok(())
}

fn reject_extra(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.next().is_some() {
        return Err("Unexpected arguments".into());
    }

    Ok(())
}

fn last_arg(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    missing: &'static str,
) -> Result<std::ffi::OsString, Box<dyn std::error::Error>> {
    let value = args.next().ok_or(missing)?;
    reject_extra(args)?;
    Ok(value)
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
    let mut delayed = 0;

    for import in image.imports()? {
        use object::read::{ImportFlags, NameOrOrdinal};

        let import = import?;
        let library = String::from_utf8_lossy(import.library());

        let suffix = if matches!(import.flags(), ImportFlags::Pe { delay: true }) {
            delayed += 1;
            " [delay-load]"
        } else {
            ""
        };

        match import.name() {
            NameOrOrdinal::Name(name) => {
                println!("  {library}!{}{suffix}", String::from_utf8_lossy(name));
            }
            NameOrOrdinal::Ordinal(ordinal) => {
                println!("  {library}!#{ordinal}{suffix}");
            }
        }

        count += 1;
    }

    println!("\nImported symbols: {count}");
    println!("Ordinary imports: {}", count - delayed);
    println!("Delay-loaded imports: {delayed}");

    Ok(())
}

fn check_imports(
    path: &std::path::Path,
    application_local: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let report = if application_local {
        unsafe { nativ::imports::check_application_imports(path)? }
    } else {
        let data = std::fs::read(path)?;
        unsafe { nativ::imports::check_system_imports(&data)? }
    };

    println!("File: {}", path.display());
    println!("Checked imports: {}", report.checked);
    println!(
        "Resolved imports: {}",
        report.checked - report.unresolved.len()
    );
    println!("Unresolved imports: {}", report.unresolved.len());

    if application_local {
        println!("Resolved via system search: {}", report.system_resolved);
        println!(
            "Resolved via application-local candidates: {}",
            report.local_resolved
        );
    }

    for import in &report.unresolved {
        println!("  {import}");
    }

    Ok(())
}

fn inspect_modules(pid: u32, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::HashSet;

    let data = std::fs::read(path)?;
    let image = nativ::pe::parse(&data)?;

    let mut declared = HashSet::new();

    for import in image.imports()? {
        let import = import?;

        declared.insert(String::from_utf8_lossy(import.library()).to_ascii_lowercase());
    }

    let modules = nativ::modules::snapshot(pid)?;

    println!("Process ID: {pid}");
    println!("Reference executable: {}", path.display());
    println!("Loaded modules: {}", modules.len());

    for module in modules {
        let status = if declared.contains(&module.name.to_ascii_lowercase()) {
            "directly declared"
        } else {
            "not directly declared"
        };

        println!("  {} [{status}] | {}", module.name, module.path.display(),);
    }

    Ok(())
}

fn audit_imports(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use nativ::imports::Finding;

    let entries = nativ::imports::audit_imports(path)?;

    println!("File: {}", path.display());
    println!("Static import audit");

    for entry in &entries {
        let delay = if entry.delayed { " [delay-load]" } else { "" };

        let finding = match entry.finding {
            Finding::ExportFound => "export found",
            Finding::ForwardedExport => "forwarded export",
            Finding::MissingExport => "export missing",
            Finding::MissingCandidate => "DLL candidate missing",
            Finding::ApiSet => "API-set resolution required",
            Finding::InvalidName => "invalid library name",
            Finding::UnreadableCandidate => "candidate inspection failed",
        };

        print!("  {}!{}{delay}: {finding}", entry.library, entry.symbol,);

        if let Some(candidate) = &entry.candidate {
            print!(" | {}", candidate.display());
        }

        if let Some(error) = &entry.error {
            print!(" | {error}");
        }

        println!();
    }

    println!("\nAudited imports: {}", entries.len());

    for (finding, label) in [
        (Finding::ExportFound, "Exports found"),
        (Finding::ForwardedExport, "Forwarded exports"),
        (Finding::MissingExport, "Missing exports"),
        (Finding::MissingCandidate, "Missing DLL candidates"),
        (Finding::ApiSet, "API-set imports"),
        (Finding::InvalidName, "Invalid library names"),
        (Finding::UnreadableCandidate, "Inspection failures"),
    ] {
        let count = entries
            .iter()
            .filter(|entry| entry.finding == finding)
            .count();

        println!("{label}: {count}");
    }

    Ok(())
}

fn prepare_image(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use nativ::pe::{ImportSymbol, ProtectedImage, import_slots, protection_plan};

    const MAXIMUM_IMAGE_SIZE: usize = 256 * 1024 * 1024;

    let path = path.canonicalize()?;
    let data = std::fs::read(&path)?;

    let image = nativ::pe::parse(&data)?;
    let preferred = image.relative_address_base();

    let slots = import_slots(&data)?;
    let plan = protection_plan(&data)?;
    let mapped = ProtectedImage::new(&data, MAXIMUM_IMAGE_SIZE)?;

    let prepared = nativ::pe::prepare_image(&data, mapped.base(), MAXIMUM_IMAGE_SIZE)?;

    println!("File: {}", path.display());
    println!("Architecture: x86-64");
    println!("Preferred base: {preferred:#018x}");
    println!("Mapped base:    {:#018x}", mapped.base());
    println!("Image size: {} bytes", prepared.bytes.len());
    println!("Entry RVA: {:#010x}", prepared.entry_rva);
    println!("Applied relocations: {}", prepared.relocations);

    println!("\nMemory regions:");

    let mut verified = 0;

    for region in &plan {
        let access = region.access;

        println!(
            "  {:#010x}..{:#010x} | {}{}{}",
            region.range.start,
            region.range.end,
            if access.read { 'R' } else { '-' },
            if access.write { 'W' } else { '-' },
            if access.execute { 'X' } else { '-' },
        );

        if access.read || access.write {
            let actual = mapped.read_region(region.range.start, region.range.len())?;

            if actual != &prepared.bytes[region.range.clone()] {
                return Err("Mapped image verification failed".into());
            }

            verified += actual.len();
        }
    }

    println!("\nOrdinary imports:");

    for slot in &slots {
        let symbol = match &slot.symbol {
            ImportSymbol::Name(name) => name.clone(),
            ImportSymbol::Ordinal(ordinal) => format!("#{ordinal}"),
        };

        println!("  {:#010x} | {}!{}", slot.rva, slot.library, symbol,);
    }

    println!("\nImport address slots: {}", slots.len());
    println!("Verified mapped bytes: {verified}");
    println!("Image prepared; entry point not executed.");

    Ok(())
}

fn release_version() -> String {
    env!("CARGO_PKG_VERSION").replace('+', ".")
}

fn print_help() {
    println!("Nativ {}", release_version());
    println!();
    println!("USAGE");
    println!("    nativ-cli <command> [arguments]");
    println!();
    println!("COMMANDS");

    for (command, description) in [
        ("doctor", "Inspect host capabilities"),
        (
            "translate-shader <bin> <register>",
            "Translate supported RDNA instructions to HLSL",
        ),
        ("inspect <exe>", "Inspect executable metadata"),
        ("prepare-image <exe>", "Prepare and verify an image"),
        ("audit-imports <exe>", "Perform static dependency analysis"),
        ("check-imports <exe>", "Resolve system imports"),
        ("check-app-imports <exe>", "Resolve application imports"),
        ("modules <pid> <exe>", "Inspect process modules"),
        ("run-native <exe> [args]", "Launch a Windows application"),
        ("run-module <dll>", "Execute a trusted host module"),
        (
            "run-graphics-module <dll>",
            "Execute a trusted graphics module",
        ),
        ("help", "Display command reference"),
        ("version", "Display version information"),
    ] {
        println!("    {command:<38}{description}");
    }

    println!();
    println!("Execution and dynamic import resolution require trusted binaries.");
    println!("Native execution is not sandboxed.");
}

fn translate_shader(
    path: &std::path::Path,
    register: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};

    const MAXIMUM_SHADER_SIZE: u64 = 65536;

    let file = std::fs::File::open(path)?;
    let mut code = Vec::new();

    file.take(MAXIMUM_SHADER_SIZE + 1).read_to_end(&mut code)?;

    if code.len() as u64 > MAXIMUM_SHADER_SIZE {
        return Err("Shader exceeds configured size limit".into());
    }

    let translated = nativ::shader::translate(&code, register)?;

    std::io::stdout().lock().write_all(translated.as_bytes())?;

    Ok(())
}
