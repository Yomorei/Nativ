use nativ::{gpu::Gpu, queue::Queue};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, ID3D12CommandAllocator, ID3D12GraphicsCommandList,
    ID3D12PipelineState,
};
use windows::core::{Interface, Result};

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn command_submission() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    unsafe {
        let allocator: ID3D12CommandAllocator = gpu
            .device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;

        let list: ID3D12GraphicsCommandList = gpu.device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            None::<&ID3D12PipelineState>,
        )?;

        for expected in 1..=2 {
            list.Close()?;

            let value = queue.submit(&[Some(list.cast()?)])?;

            assert_eq!(value, expected);

            queue.wait(value)?;

            if expected == 1 {
                allocator.Reset()?;
                list.Reset(&allocator, None::<&ID3D12PipelineState>)?;
            }
        }
    }

    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn queue_completion() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    assert_eq!(queue.completed_value()?, 0);
    assert!(queue.is_complete(0)?);
    assert!(queue.is_complete(1).is_err());
    assert!(queue.wait(1).is_err());

    let allocator: ID3D12CommandAllocator = unsafe {
        gpu.device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?
    };

    let list: ID3D12GraphicsCommandList = unsafe {
        gpu.device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            None::<&ID3D12PipelineState>,
        )?
    };

    unsafe {
        list.Close()?;
    }

    let value = unsafe { queue.submit(&[Some(list.cast()?)])? };

    std::thread::scope(|scope| -> Result<()> {
        let first = scope.spawn(|| queue.wait(value));
        let second = scope.spawn(|| queue.wait(value));

        first.join().unwrap()?;
        second.join().unwrap()?;

        Ok(())
    })?;

    assert!(queue.is_complete(value)?);
    assert_eq!(queue.completed_value()?, value);
    assert!(queue.is_complete(value + 1).is_err());

    Ok(())
}
