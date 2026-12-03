use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_nativ");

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
