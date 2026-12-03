use std::{ptr, slice};

use nativ::{
    buffer::{Heap, create_buffer},
    gpu::Gpu,
    queue::Queue,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_RANGE, ID3D12CommandAllocator, ID3D12GraphicsCommandList,
    ID3D12PipelineState,
};
use windows::core::{Interface, Result};

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn buffer_transfer() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    let data: Vec<u8> = (0..4096).map(|index| (index % 251) as u8).collect();

    let size = data.len() as u64;

    let upload = create_buffer(&gpu.device, size, Heap::Upload)?;
    let local = create_buffer(&gpu.device, size, Heap::Default)?;
    let readback = create_buffer(&gpu.device, size, Heap::Readback)?;

    let empty = D3D12_RANGE { Begin: 0, End: 0 };

    let range = D3D12_RANGE {
        Begin: 0,
        End: data.len(),
    };

    unsafe {
        let mut mapped = ptr::null_mut();

        upload.Map(0, Some(&empty), Some(&mut mapped))?;

        ptr::copy_nonoverlapping(data.as_ptr(), mapped.cast::<u8>(), data.len());

        upload.Unmap(0, Some(&range));

        let allocator: ID3D12CommandAllocator = gpu
            .device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;

        let list: ID3D12GraphicsCommandList = gpu.device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            None::<&ID3D12PipelineState>,
        )?;

        list.CopyBufferRegion(&local, 0, &upload, 0, size);
        list.Close()?;

        let value = queue.submit(&[Some(list.cast()?)])?;
        queue.wait(value)?;

        allocator.Reset()?;
        list.Reset(&allocator, None::<&ID3D12PipelineState>)?;

        list.CopyBufferRegion(&readback, 0, &local, 0, size);
        list.Close()?;

        let value = queue.submit(&[Some(list.cast()?)])?;
        queue.wait(value)?;

        let mut mapped = ptr::null_mut();

        readback.Map(0, Some(&range), Some(&mut mapped))?;

        let result = slice::from_raw_parts(mapped.cast::<u8>(), data.len());

        let matches = result == data.as_slice();

        readback.Unmap(0, Some(&empty));

        assert!(matches);
    }

    Ok(())
}
