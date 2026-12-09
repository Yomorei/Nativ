use std::slice;

use windows::Win32::Graphics::Direct3D::{Fxc::D3DCompile, ID3DBlob, ID3DInclude};
use windows::core::{PCSTR, Result};

pub fn compile(source: &[u8], entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    if let Some(compiler) = std::env::var_os("NATIV_TEST_DXC") {
        return Ok(compile_dxil(&compiler, source, entry, target));
    }

    let mut shader: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;

    unsafe {
        let result = D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None::<&ID3DInclude>,
            entry,
            target,
            0,
            0,
            &mut shader,
            Some(&mut errors),
        );

        if let Err(error) = result {
            if let Some(errors) = errors {
                let bytes = slice::from_raw_parts(
                    errors.GetBufferPointer().cast::<u8>(),
                    errors.GetBufferSize(),
                );

                panic!("{}", String::from_utf8_lossy(bytes));
            }

            return Err(error);
        }

        let shader = shader.expect("Missing compiled shader");

        Ok(slice::from_raw_parts(
            shader.GetBufferPointer().cast::<u8>(),
            shader.GetBufferSize(),
        )
        .to_vec())
    }
}

fn compile_dxil(compiler: &std::ffi::OsStr, source: &[u8], entry: PCSTR, target: PCSTR) -> Vec<u8> {
    use std::{
        path::PathBuf,
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    let entry = unsafe { entry.to_string() }.unwrap();
    let target = unsafe { target.to_string() }.unwrap();

    let target = match target.as_str() {
        "vs_5_1" => "vs_6_0",
        "ps_5_1" => "ps_6_0",
        "cs_5_1" => "cs_6_0",
        _ => panic!("Unsupported shader target: {target}"),
    };

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "dxil-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed),
    ));

    std::fs::create_dir_all(&directory).unwrap();

    let input = directory.join("shader.hlsl");
    let output = directory.join("shader.dxil");

    std::fs::write(&input, source).unwrap();

    let result = Command::new(compiler)
        .args(["-T", target, "-E", &entry, "-O3", "-WX", "-Fo"])
        .arg(&output)
        .arg(&input)
        .output();

    let bytecode = std::fs::read(&output);

    std::fs::remove_dir_all(&directory).unwrap();

    let result = result.expect("Failed to execute DXC >:()");

    assert!(
        result.status.success(),
        "DXC: {}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr),
    );

    let bytecode = bytecode.unwrap();

    println!("DXIL: {target} | Entry: {entry} | {} bytes", bytecode.len());

    bytecode
}
