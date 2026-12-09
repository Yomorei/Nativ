use std::{
    ffi::OsString,
    mem::size_of,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
};

use windows::Win32::Foundation::{E_INVALIDARG, ERROR_BAD_LENGTH, ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::core::{Error, Result};

#[derive(Debug)]
pub struct Module {
    pub name: String,
    pub path: PathBuf,
}

fn snapshot_handle(pid: u32) -> Result<OwnedHandle> {
    if pid == 0 {
        return Err(Error::from_hresult(E_INVALIDARG));
    }

    for attempt in 0..8 {
        match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) } {
            Ok(handle) => {
                return Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) });
            }
            Err(error) if error.code() == ERROR_BAD_LENGTH.to_hresult() && attempt < 7 => {
                std::thread::yield_now();
            }
            Err(error) => return Err(error),
        }
    }

    Err(Error::from_hresult(ERROR_BAD_LENGTH.to_hresult()))
}

fn terminated(buffer: &[u16]) -> &[u16] {
    let length = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());

    &buffer[..length]
}

pub fn snapshot(pid: u32) -> Result<Vec<Module>> {
    let snapshot = snapshot_handle(pid)?;
    let handle = HANDLE(snapshot.as_raw_handle());

    let mut entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };

    unsafe {
        Module32FirstW(handle, &mut entry)?;
    }

    let mut modules = Vec::new();

    loop {
        modules.push(Module {
            name: String::from_utf16_lossy(terminated(&entry.szModule)),
            path: PathBuf::from(OsString::from_wide(terminated(&entry.szExePath))),
        });

        match unsafe { Module32NextW(handle, &mut entry) } {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => {
                break;
            }
            Err(error) => return Err(error),
        }
    }

    Ok(modules)
}
