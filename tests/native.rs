use std::{fs, path::Path, process::Command};

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};

type Transform = unsafe extern "system" fn(u64, extern "system" fn(u64) -> u64) -> u64;

extern "system" fn transform(value: u64) -> u64 {
    value.wrapping_add(7)
}

#[test]
fn native_interoperability() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let directory =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("native-{}", std::process::id()));

    fs::create_dir_all(&directory).unwrap();

    let output = Command::new("rustc")
        .current_dir(root)
        .args([
            "--edition=2024",
            "--crate-type=cdylib",
            "--crate-name=nativ_fixture",
            "--target=x86_64-pc-windows-msvc",
            "-O",
            "--out-dir",
        ])
        .arg(&directory)
        .arg(root.join("tests/fixtures/native.rs"))
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let path = directory.join("nativ_fixture.dll");

    {
        let library = unsafe {
            Library::load_with_flags(
                &path,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .unwrap();

        let function = unsafe { library.get::<Transform>(b"nativ_transform\0") }.unwrap();

        assert_eq!(unsafe { function(10, transform) }, 34);
        assert_eq!(unsafe { function(100, transform) }, 214);
        assert_eq!(unsafe { function(0, transform) }, 14);
    }

    let result = unsafe { nativ::runtime::run_module(&path) }.unwrap();

    assert_eq!(result, 0);

    fs::remove_dir_all(directory).unwrap();
}
