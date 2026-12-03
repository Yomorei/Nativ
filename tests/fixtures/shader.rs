use std::slice;

use windows::Win32::Graphics::Direct3D::{Fxc::D3DCompile, ID3DBlob, ID3DInclude};
use windows::core::{PCSTR, Result};

pub fn compile(source: &[u8], entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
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
