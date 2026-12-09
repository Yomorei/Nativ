use std::{
    mem::{offset_of, size_of},
    path::PathBuf,
    process::Command,
};

use nativ::{abi::HostApi, runtime::run_module};

#[test]
#[ignore = "requires the MSVC x64 developer environment"]
fn c_abi_interoperability() {
    assert_eq!(size_of::<HostApi>(), 48);
    assert_eq!(offset_of!(HostApi, page_size), 0);
    assert_eq!(offset_of!(HostApi, counter_frequency), 8);
    assert_eq!(offset_of!(HostApi, counter), 16);
    assert_eq!(offset_of!(HostApi, context), 24);
    assert_eq!(offset_of!(HostApi, allocate_pages), 32);
    assert_eq!(offset_of!(HostApi, release_pages), 40);

    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/guest.c");

    let directory =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("c-abi-{}", std::process::id()));

    std::fs::create_dir_all(&directory).unwrap();

    let output = Command::new("cl.exe")
        .current_dir(&directory)
        .args([
            "/nologo", "/TC", "/std:c17", "/W4", "/WX", "/O2", "/MT", "/LD",
        ])
        .arg(source)
        .args(["/link", "/OUT:nativ_guest.dll"])
        .output()
        .expect("MSVC x64 compiler unavailable");

    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let module = directory.join("nativ_guest.dll");
    let result = unsafe { run_module(&module) };
    let graphics_result = unsafe { nativ::graphics_host::run_graphics_module(&module) };

    let executable = env!("CARGO_BIN_EXE_nativ-cli");

    for command in ["run-module", "run-graphics-module"] {
        let output = Command::new(executable)
            .arg(command)
            .arg(&module)
            .output()
            .unwrap();

        assert_eq!(
            output.status.code(),
            Some(0),
            "{command}: {}",
            String::from_utf8_lossy(&output.stderr),
        );

        let missing = Command::new(executable).arg(command).output().unwrap();

        assert!(!missing.status.success());

        let unexpected = Command::new(executable)
            .arg(command)
            .arg(&module)
            .arg("unexpected")
            .output()
            .unwrap();

        assert!(!unexpected.status.success());
    }

    std::fs::remove_dir_all(directory).unwrap();

    assert_eq!(result.unwrap(), 0);
    assert_eq!(graphics_result.unwrap(), 0);
}
