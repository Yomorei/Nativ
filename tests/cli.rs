use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_nativ-cli");

#[test]
fn inspect_executable() {
    let output = Command::new(EXE).args(["inspect", EXE]).output().unwrap();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(stdout.contains("Architecture: X86_64"));
    assert!(stdout.contains("Imported functions:"));
    assert!(stdout.contains("D3D12CreateDevice"));
    assert!(stdout.contains("Imported symbols:"));
}

#[test]
fn reject_missing_path() {
    let output = Command::new(EXE).arg("inspect").output().unwrap();

    assert!(!output.status.success());
}

#[test]
fn reject_unknown_command() {
    let output = Command::new(EXE).arg("unknown").output().unwrap();

    assert!(!output.status.success());
}

#[test]
fn check_executable_imports() {
    let output = Command::new(EXE)
        .args(["check-imports", EXE])
        .output()
        .unwrap();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(stdout.contains("Checked imports:"));
    assert!(stdout.contains("Resolved imports:"));
    assert!(stdout.contains("Unresolved imports:"));
    assert!(!stdout.contains("d3d12.dll!D3D12CreateDevice"));
}

#[test]
fn run_native_arguments() {
    let direct = Command::new(EXE).args(["inspect", EXE]).output().unwrap();

    let launched = Command::new(EXE)
        .args(["run-native", EXE, "inspect", EXE])
        .output()
        .unwrap();

    assert!(launched.status.success());
    assert_eq!(launched.status, direct.status);
    assert_eq!(launched.stdout, direct.stdout);
    assert_eq!(launched.stderr, direct.stderr);
}

#[test]
fn run_native_exit_status() {
    let direct = Command::new(EXE).arg("unknown").output().unwrap();

    let launched = Command::new(EXE)
        .args(["run-native", EXE, "unknown"])
        .output()
        .unwrap();

    assert!(!launched.status.success());
    assert_eq!(launched.status, direct.status);
}

#[test]
fn run_native_working_directory() {
    let name = std::path::Path::new(EXE).file_name().unwrap();

    let output = Command::new(EXE)
        .args(["run-native", EXE, "inspect"])
        .arg(name)
        .output()
        .unwrap();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(stdout.contains("Architecture: X86_64"));
}

#[test]
fn run_native_missing_path() {
    let output = Command::new(EXE).arg("run-native").output().unwrap();

    assert!(!output.status.success());
}

#[test]
fn prepare_image_command() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    let output = std::process::Command::new(executable)
        .args(["prepare-image", executable])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );

    let stdout = String::from_utf8(output.stdout).unwrap();

    for expected in [
        "Architecture: x86-64",
        "Preferred base:",
        "Mapped base:",
        "Applied relocations:",
        "Memory regions:",
        "Import address slots:",
        "Verified mapped bytes:",
        "Image prepared; entry point not executed.",
    ] {
        assert!(stdout.contains(expected), "Missing output: {expected}");
    }
}

#[test]
fn reject_invalid_prepare_image_arguments() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    for arguments in [
        vec!["prepare-image"],
        vec!["prepare-image", executable, "unexpected"],
    ] {
        let output = std::process::Command::new(executable)
            .args(arguments)
            .output()
            .unwrap();

        assert!(!output.status.success());
    }
}

#[test]
fn release_help() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    for arguments in [vec![], vec!["help"], vec!["--help"], vec!["-h"]] {
        let output = std::process::Command::new(executable)
            .args(arguments)
            .output()
            .unwrap();

        assert!(output.status.success());

        let text = String::from_utf8(output.stdout).unwrap();

        for expected in [
            "Nativ",
            "USAGE",
            "COMMANDS",
            "doctor",
            "prepare-image",
            "audit-imports",
            "run-native",
        ] {
            assert!(text.contains(expected));
        }

        assert!(!text.contains("Technical Preview"));
    }
}

#[test]
fn release_version() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    let expected = format!("Nativ {}", env!("CARGO_PKG_VERSION").replace('+', "."),);

    for command in ["version", "--version", "-V"] {
        let output = std::process::Command::new(executable)
            .arg(command)
            .output()
            .unwrap();

        assert!(output.status.success());

        let text = String::from_utf8(output.stdout).unwrap();
        assert_eq!(text.trim(), expected);
    }
}

#[test]
fn reject_invalid_release_arguments() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    for command in ["help", "version", "doctor"] {
        let output = std::process::Command::new(executable)
            .args([command, "unexpected"])
            .output()
            .unwrap();

        assert!(!output.status.success());
    }
}

#[test]
fn translate_shader_command() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rdna_float.bin");

    let data = std::fs::read(&fixture).unwrap();
    let expected = nativ::shader::translate(&data, 2).unwrap();

    let output = std::process::Command::new(executable)
        .arg("translate-shader")
        .arg(&fixture)
        .arg("2")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );

    assert_eq!(output.stdout, expected.as_bytes());
}

#[test]
fn reject_invalid_shader_arguments() {
    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rdna_float.bin");

    let output = std::process::Command::new(executable)
        .arg("translate-shader")
        .output()
        .unwrap();

    assert!(!output.status.success());

    for register in ["256", "-1", "invalid", "255"] {
        let output = std::process::Command::new(executable)
            .arg("translate-shader")
            .arg(&fixture)
            .arg(register)
            .output()
            .unwrap();

        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}
