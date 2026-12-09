use std::{collections::HashMap, ffi::c_void, ptr, sync::Mutex};

use crate::memory::Memory;

use std::{error::Error, path::Path};

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::{abi::HostApi, memory::page_size};

type Entry = unsafe extern "system" fn(*const HostApi) -> i32;

extern "system" fn counter() -> i64 {
    let mut value = 0;

    match unsafe { QueryPerformanceCounter(&mut value) } {
        Ok(()) => value,
        Err(_) => -1,
    }
}

#[doc = "# Safety\nThe module and its dependencies must be trusted native code.\nIts entry point must conform to the host ABI and must not retain\nthe host pointer or leave module-owned threads running after returning."]
pub unsafe fn run_module(path: &Path) -> Result<i32, Box<dyn Error>> {
    let path = path.canonicalize()?;

    let mut frequency = 0;

    unsafe {
        QueryPerformanceFrequency(&mut frequency)?;
    }

    let allocations = Allocations::default();

    let host = HostApi {
        page_size: page_size(),
        counter_frequency: frequency,
        counter,
        context: ptr::from_ref(&allocations).cast(),
        allocate_pages,
        release_pages,
    };

    let library = unsafe {
        Library::load_with_flags(
            &path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?
    };

    let entry = unsafe { library.get::<Entry>(b"nativ_entry\0")? };

    Ok(unsafe { entry(&host) })
}

type Allocations = Mutex<HashMap<usize, Memory>>;

unsafe extern "system" fn allocate_pages(context: *const c_void, size: usize) -> *mut u8 {
    let Some(allocations) = (unsafe { context.cast::<Allocations>().as_ref() }) else {
        return ptr::null_mut();
    };

    let Some(size) = size.checked_next_multiple_of(page_size()) else {
        return ptr::null_mut();
    };

    let Ok(mut memory) = Memory::reserve(size) else {
        return ptr::null_mut();
    };

    let Ok(bytes) = memory.commit(0, size) else {
        return ptr::null_mut();
    };

    let address = bytes.as_mut_ptr();

    let Ok(mut allocations) = allocations.lock() else {
        return ptr::null_mut();
    };

    if allocations.try_reserve(1).is_err() {
        return ptr::null_mut();
    }

    allocations.insert(address.addr(), memory);

    address
}

unsafe extern "system" fn release_pages(context: *const c_void, address: *mut u8) -> i32 {
    let Some(allocations) = (unsafe { context.cast::<Allocations>().as_ref() }) else {
        return -1;
    };

    let Ok(mut allocations) = allocations.lock() else {
        return -1;
    };

    let Some(memory) = allocations.remove(&address.addr()) else {
        return -1;
    };

    if let Err(memory) = memory.release() {
        allocations.insert(address.addr(), memory);
        return -1;
    }

    0
}

pub fn run_native(
    path: &Path,
    args: &[std::ffi::OsString],
) -> Result<std::process::ExitStatus, Box<dyn Error>> {
    let path = path.canonicalize()?;

    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err("Expected an executable file".into());
    }

    let data = std::fs::read(&path)?;
    crate::pe::parse(&data)?;
    drop(data);

    let directory = path.parent().ok_or("Missing application directory")?;

    let status = std::process::Command::new(&path)
        .args(args)
        .current_dir(directory)
        .status()?;

    Ok(status)
}
