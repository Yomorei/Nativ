use std::{ffi::c_void, ptr};

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_POINTER};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{Error, IUnknown, Interface, Result};

use crate::{
    buffer::{Heap, create_buffer},
    queue::Queue,
};

pub(crate) unsafe extern "system" fn copy_to_readback(
    context: *const c_void,
    source: *mut c_void,
    size: u64,
    output: *mut *mut c_void,
) -> i32 {
    if output.is_null() {
        return E_POINTER.0;
    }

    unsafe {
        output.write(ptr::null_mut());
    }

    if context.is_null() || source.is_null() || size == 0 {
        return E_INVALIDARG.0;
    }

    let device = unsafe { &*context.cast::<ID3D12Device>() };

    let Some(source) = (unsafe { ID3D12Resource::from_raw_borrowed(&source) }) else {
        return E_POINTER.0;
    };

    match unsafe { copy_upload(device, source, size) } {
        Ok(resource) => {
            unsafe {
                output.write(resource.into_raw());
            }

            0
        }
        Err(error) => error.code().0,
    }
}

unsafe fn copy_upload(
    device: &ID3D12Device,
    source: &ID3D12Resource,
    size: u64,
) -> Result<ID3D12Resource> {
    let description = unsafe { source.GetDesc() };

    if description.Dimension != D3D12_RESOURCE_DIMENSION_BUFFER || size > description.Width {
        return Err(Error::from_hresult(E_INVALIDARG));
    }

    let mut properties = D3D12_HEAP_PROPERTIES::default();

    unsafe {
        source.GetHeapProperties(Some(&mut properties), None)?;
    }

    if properties.Type != D3D12_HEAP_TYPE_UPLOAD {
        return Err(Error::from_hresult(E_INVALIDARG));
    }

    let mut owner: Option<ID3D12Device> = None;

    unsafe {
        source.GetDevice(&mut owner)?;
    }

    let owner = owner.ok_or_else(|| Error::from_hresult(E_FAIL))?;

    if owner.cast::<IUnknown>()?.as_raw() != device.cast::<IUnknown>()?.as_raw() {
        return Err(Error::from_hresult(E_INVALIDARG));
    }

    let source = source.clone();
    let readback = create_buffer(device, size, Heap::Readback)?;
    let mut queue = Queue::new(device)?;

    let allocator: ID3D12CommandAllocator =
        unsafe { device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)? };

    let list: ID3D12GraphicsCommandList = unsafe {
        device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            None::<&ID3D12PipelineState>,
        )?
    };

    unsafe {
        list.CopyBufferRegion(&readback, 0, &source, 0, size);
        list.Close()?;
    }

    let command: ID3D12CommandList = list.cast()?;

    let completion = unsafe { queue.submit(&[Some(command)]) }.and_then(|fence| queue.wait(fence));

    if let Err(error) = completion {
        std::mem::forget((queue, allocator, list, source, readback));
        return Err(error);
    }

    Ok(readback)
}
