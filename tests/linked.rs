use std::{error::Error, fs, io, path::Path, process::Command};

#[test]
#[ignore = "requires a built native DLL, MSVC x64 and Direct3D 12 hardware"]
fn linked_executable() -> Result<(), Box<dyn Error>> {
    let cli = Path::new(env!("CARGO_BIN_EXE_nativ-cli"));
    let release = cli.parent().ok_or("Missing executable directory")?;

    let dll = release.join("nativ.dll");
    let library = release.join("nativ.dll.lib");

    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linked.c");

    let directory =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("linked-{}", std::process::id()));

    fs::create_dir_all(&directory)?;

    let result = (|| -> Result<(), Box<dyn Error>> {
        fs::copy(&dll, directory.join("nativ.dll"))?;

        let output = Command::new("cl.exe")
            .current_dir(&directory)
            .args(["/nologo", "/TC", "/std:c17", "/W4", "/WX", "/O2", "/MT"])
            .arg(source)
            .arg("/link")
            .arg(library)
            .args(["dxguid.lib", "/OUT:linked.exe"])
            .output()?;

        if !output.status.success() {
            return Err(io::Error::other(format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            ))
            .into());
        }

        let audit = Command::new(cli)
            .arg("audit-imports")
            .arg(directory.join("linked.exe"))
            .output()?;

        if !audit.status.success() {
            return Err(
                io::Error::other(String::from_utf8_lossy(&audit.stderr).into_owned()).into(),
            );
        }

        let report = String::from_utf8(audit.stdout)?;

        for symbol in [
            "nativ_create_device",
            "nativ_create_upload_buffer",
            "nativ_copy_to_readback",
        ] {
            let expected = format!("nativ.dll!{symbol}: export found");

            if !report.contains(&expected) {
                return Err(io::Error::other(format!("Missing export: {symbol}")).into());
            }
        }

        let local = directory.join("nativ.dll");
        let unavailable = directory.join("nativ.dll.disabled");

        fs::rename(&local, &unavailable)?;

        let missing = nativ::imports::audit_imports(&directory.join("linked.exe"))?;

        assert_eq!(
            missing
                .iter()
                .filter(|entry| {
                    entry.library == "nativ.dll"
                        && entry.finding == nativ::imports::Finding::MissingCandidate
                })
                .count(),
            3,
        );

        fs::write(&local, b"Invalid PE image")?;

        let invalid = nativ::imports::audit_imports(&directory.join("linked.exe"))?;

        assert_eq!(
            invalid
                .iter()
                .filter(|entry| {
                    entry.library == "nativ.dll"
                        && entry.finding == nativ::imports::Finding::UnreadableCandidate
                })
                .count(),
            3,
        );

        fs::remove_file(&local)?;
        fs::rename(&unavailable, &local)?;

        let status = Command::new(cli)
            .arg("run-native")
            .arg(directory.join("linked.exe"))
            .status()?;

        if !status.success() {
            return Err(io::Error::other(format!("Linked executable failed: {status}")).into());
        }

        Ok(())
    })();

    let cleanup = fs::remove_dir_all(&directory);

    result?;
    cleanup?;

    Ok(())
}
