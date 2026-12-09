use std::{error::Error, ffi::c_void, mem::size_of, path::Path, ptr};

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};

use windows::Win32::Foundation::{E_INVALIDARG, E_POINTER};
use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::core::Interface;

use crate::{
    buffer::{Heap, create_buffer},
    gpu::Gpu,
};

pub const GRAPHICS_ABI_VERSION: u32 = 1;

#[repr(C)]
pub struct GraphicsHostV1 {
    pub version: u32,
    pub struct_size: u32,
    pub context: *const c_void,
    pub create_upload_buffer:
        unsafe extern "system" fn(*const c_void, u64, *mut *mut c_void) -> i32,
    pub copy_to_readback:
        unsafe extern "system" fn(*const c_void, *mut c_void, u64, *mut *mut c_void) -> i32,
}

unsafe extern "system" fn create_upload_buffer(
    context: *const c_void,
    size: u64,
    output: *mut *mut c_void,
) -> i32 {
    if output.is_null() {
        return E_POINTER.0;
    }

    unsafe {
        output.write(ptr::null_mut());
    }

    if context.is_null() || size == 0 {
        return E_INVALIDARG.0;
    }

    let device = unsafe { &*context.cast::<ID3D12Device>() };

    match create_buffer(device, size, Heap::Upload) {
        Ok(resource) => {
            unsafe {
                output.write(resource.into_raw());
            }

            0
        }
        Err(error) => error.code().0,
    }
}

#[doc = "# Safety\nThe module and its dependencies must be trusted.\nThe module must finish using the host context before returning,\nrelease its resources and complete any outstanding GPU work."]
pub unsafe fn run_graphics_module(path: &Path) -> Result<i32, Box<dyn Error>> {
    let path = path.canonicalize()?;
    let gpu = Gpu::new()?;

    let host = GraphicsHostV1 {
        version: GRAPHICS_ABI_VERSION,
        struct_size: size_of::<GraphicsHostV1>() as u32,
        context: ptr::from_ref(&gpu.device).cast(),
        create_upload_buffer,
        copy_to_readback: crate::graphics_copy::copy_to_readback,
    };

    let library = unsafe {
        Library::load_with_flags(
            &path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?
    };

    let entry = unsafe {
        library.get::<unsafe extern "system" fn(*const GraphicsHostV1) -> i32>(
            b"nativ_graphics_entry_v1\0",
        )?
    };

    Ok(unsafe { entry(&host) })
}

#[doc = "# Safety\nA non-null output must point to writable pointer storage.\nThe caller owns the returned COM reference."]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn nativ_create_device(output: *mut *mut c_void) -> i32 {
    if output.is_null() {
        return E_POINTER.0;
    }

    unsafe {
        output.write(ptr::null_mut());
    }

    match Gpu::new() {
        Ok(gpu) => {
            unsafe {
                output.write(gpu.device.into_raw());
            }

            0
        }
        Err(error) => error.code().0,
    }
}

#[doc = "# Safety\nThe device must be a live ID3D12Device interface.\nA non-null output must point to writable pointer storage."]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn nativ_create_upload_buffer(
    device: *mut c_void,
    size: u64,
    output: *mut *mut c_void,
) -> i32 {
    let context = unsafe { ID3D12Device::from_raw_borrowed(&device) }
        .map_or(ptr::null(), |device| ptr::from_ref(device).cast());

    unsafe { create_upload_buffer(context, size, output) }
}

#[doc = "# Safety\nThe device and source must be live COM interfaces.\nThe source must remain valid and unmodified during the copy.\nA non-null output must point to writable pointer storage."]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn nativ_copy_to_readback(
    device: *mut c_void,
    source: *mut c_void,
    size: u64,
    output: *mut *mut c_void,
) -> i32 {
    let context = unsafe { ID3D12Device::from_raw_borrowed(&device) }
        .map_or(ptr::null(), |device| ptr::from_ref(device).cast());

    unsafe { crate::graphics_copy::copy_to_readback(context, source, size, output) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn graphics_abi_layout() {
        assert_eq!(size_of::<GraphicsHostV1>(), 32);
        assert_eq!(offset_of!(GraphicsHostV1, copy_to_readback), 24);
        assert_eq!(offset_of!(GraphicsHostV1, version), 0);
        assert_eq!(offset_of!(GraphicsHostV1, struct_size), 4);
        assert_eq!(offset_of!(GraphicsHostV1, context), 8);
        assert_eq!(offset_of!(GraphicsHostV1, create_upload_buffer), 16);
    }
}
