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
    dispatch_and_verify(include_bytes!("fixtures/compute.hlsl"), |index| {
        index * 3 + 7
    })
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_compute_dispatch() -> Result<()> {
    let program = [
        0x00, 0x03, 0x04, 0x7e, 0x02, 0x03, 0x04, 0x4a, 0x02, 0x03, 0x04, 0x3a, 0x00, 0x00, 0x81,
        0xbf,
    ];

    let translated = nativ::shader::translate(&program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_compute.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = 0xffff_ff00u32 + index;
        let b = index * 3 + 7;

        a.wrapping_add(b) ^ b
    })?;

    println!("Translated RDNA arithmetic: 256 GPU results verified");

    Ok(())
}

fn dispatch_and_verify(source: &[u8], expected: impl Fn(u32) -> u32) -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    let bytecode = shader::compile(source, s!("main"), s!("cs_5_1"))?;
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
            assert_eq!(value, expected(index as u32));
        }
    }

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_immediate_dispatch() -> Result<()> {
    let program = [
        0x00, 0x03, 0x04, 0x7e, 0x02, 0x03, 0x04, 0x4a, 0xd0, 0x04, 0x04, 0x4a, 0xff, 0x04, 0x04,
        0x3a, 0x78, 0x56, 0x34, 0x12, 0xc0, 0x04, 0x04, 0x4a, 0x00, 0x00, 0x81, 0xbf,
    ];

    let translated = nativ::shader::translate(&program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_compute.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = 0xffff_ff00u32 + index;
        let b = index * 3 + 7;

        (a.wrapping_add(b).wrapping_sub(16) ^ 0x1234_5678).wrapping_add(64)
    })?;

    println!("RDNA immediate arithmetic: 256 GPU results verified");

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_scalar_dispatch() -> Result<()> {
    let program = [
        0xff, 0x03, 0x80, 0xbe, 0x78, 0x56, 0x34, 0x12, 0x00, 0x03, 0xe9, 0xbe, 0x69, 0x00, 0x04,
        0x4a, 0x00, 0x04, 0x04, 0x3a, 0x02, 0x03, 0x04, 0x4a, 0x00, 0x00, 0x81, 0xbf,
    ];

    let translated = nativ::shader::translate(&program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_compute.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = 0xffff_ff00u32 + index;
        let b = index * 3 + 7;
        let scalar = 0x1234_5678u32;

        (scalar.wrapping_add(a) ^ scalar).wrapping_add(b)
    })?;

    println!("RDNA scalar/vector arithmetic: 256 GPU results verified");

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_float_dispatch() -> Result<()> {
    let program = include_bytes!("fixtures/rdna_float.bin");
    let translated = nativ::shader::translate(program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_float.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = index as f32 * 0.25 + 1.0;
        let b = 1.5f32;

        ((a + b) * 0.5 + 0.75).to_bits()
    })?;

    println!("RDNA floating-point arithmetic: 256 GPU results verified");

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_branch_dispatch() -> Result<()> {
    let program = include_bytes!("fixtures/rdna_branch.bin");
    let translated = nativ::shader::translate(program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_compute.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = 0xffff_ff00u32 + index;
        let b = index * 3 + 7;

        a.wrapping_add(b)
    })?;

    println!("RDNA forward branch: 256 GPU results verified");

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn translated_conditional_dispatch() -> Result<()> {
    let program = include_bytes!("fixtures/rdna_conditional.bin");
    let translated = nativ::shader::translate(program, 2).unwrap();

    let source = format!(
        "{translated}\n{}",
        include_str!("fixtures/translated_compute.hlsl"),
    );

    dispatch_and_verify(source.as_bytes(), |index| {
        let a = 0xffff_ff00u32 + index;
        let b = index * 3 + 7;

        a.wrapping_add(b)
    })?;

    println!("RDNA conditional branches: 256 GPU results verified");

    Ok(())
}
