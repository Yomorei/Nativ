#[path = "fixtures/shader.rs"]
mod shader;

use std::{ptr, slice};

use nativ::{
    buffer::{Heap, create_buffer, create_storage_buffer},
    gpu::Gpu,
    pipeline::ComputePipeline,
    queue::Queue,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_RANGE, ID3D12CommandAllocator, ID3D12GraphicsCommandList,
    ID3D12PipelineState,
};
use windows::core::{Interface, Result, s};

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn compute_dispatch() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    let bytecode = shader::compile(
        include_bytes!("fixtures/compute.hlsl"),
        s!("main"),
        s!("cs_5_1"),
    )?;
    let pipeline = ComputePipeline::new(&gpu.device, &bytecode)?;

    let count = 256usize;
    let size = (count * size_of::<u32>()) as u64;

    let output = create_storage_buffer(&gpu.device, size)?;
    let readback = create_buffer(&gpu.device, size, Heap::Readback)?;

    unsafe {
        let allocator: ID3D12CommandAllocator = gpu
            .device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;

        let list: ID3D12GraphicsCommandList = gpu.device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            &pipeline.state,
        )?;

        list.SetComputeRootSignature(&pipeline.root);
        list.SetComputeRootUnorderedAccessView(0, output.GetGPUVirtualAddress());

        list.Dispatch(4, 1, 1);
        list.Close()?;

        let value = queue.submit(&[Some(list.cast()?)])?;
        queue.wait(value)?;

        allocator.Reset()?;
        list.Reset(&allocator, None::<&ID3D12PipelineState>)?;

        list.CopyBufferRegion(&readback, 0, &output, 0, size);
        list.Close()?;

        let value = queue.submit(&[Some(list.cast()?)])?;
        queue.wait(value)?;

        let range = D3D12_RANGE {
            Begin: 0,
            End: size as usize,
        };

        let empty = D3D12_RANGE { Begin: 0, End: 0 };

        let mut mapped = ptr::null_mut();

        readback.Map(0, Some(&range), Some(&mut mapped))?;

        let values = slice::from_raw_parts(mapped.cast::<u32>(), count).to_vec();

        readback.Unmap(0, Some(&empty));

        for (index, value) in values.into_iter().enumerate() {
            assert_eq!(value, index as u32 * 3 + 7);
        }
    }

    Ok(())
}
