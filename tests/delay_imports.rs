use std::{path::PathBuf, process::Command};

#[test]
#[ignore = "requires the MSVC x64 developer environment"]
fn inspect_delay_imports() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/delay_imports.c");

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("delay-imports-{}", std::process::id()));

    std::fs::create_dir_all(&directory).unwrap();

    let executable = directory.join("delay_imports.exe");

    let output = Command::new("cl.exe")
        .current_dir(&directory)
        .args(["/nologo", "/TC", "/W4", "/WX", "/O2", "/MT"])
        .arg(source)
        .args([
            "/link",
            "user32.lib",
            "delayimp.lib",
            "/DELAYLOAD:user32.dll",
            "/OUT:delay_imports.exe",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let output = Command::new(env!("CARGO_BIN_EXE_nativ-cli"))
        .arg("inspect")
        .arg(&executable)
        .output()
        .unwrap();

    std::fs::remove_dir_all(directory).unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );

    let report = String::from_utf8(output.stdout)
        .unwrap()
        .to_ascii_lowercase();

    assert!(
        report.lines().any(|line| {
            line.contains("kernel32.dll!getcurrentprocessid") && !line.contains("[delay-load]")
        }),
        "{report}"
    );

    assert!(
        report.contains("user32.dll!getsystemmetrics [delay-load]"),
        "{report}"
    );

    assert!(report.contains("delay-loaded imports: 1"), "{report}");
}
