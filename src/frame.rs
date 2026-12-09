use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{Error, IUnknown, Interface, Result};

use crate::presentation::BUFFER_COUNT;
use crate::queue::Queue;

struct Frame {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: u64,
}

pub struct FrameScheduler<'a> {
    queue: &'a mut Queue,
    frames: Vec<Frame>,
    last_fence: u64,
    failed: bool,
}

impl<'a> FrameScheduler<'a> {
    pub fn new(device: &ID3D12Device, queue: &'a mut Queue) -> Result<Self> {
        let mut owner: Option<ID3D12Device> = None;

        unsafe {
            queue.raw().GetDevice(&mut owner)?;
        }

        let owner = owner.ok_or_else(|| Error::from_hresult(E_FAIL))?;

        if owner.cast::<IUnknown>()?.as_raw() != device.cast::<IUnknown>()?.as_raw() {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let mut frames = Vec::with_capacity(BUFFER_COUNT as usize);

        for _ in 0..BUFFER_COUNT {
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
                list.Close()?;
            }

            frames.push(Frame {
                allocator,
                list,
                fence: 0,
            });
        }

        Ok(Self {
            queue,
            frames,
            last_fence: 0,
            failed: false,
        })
    }

    #[doc = "# Safety\nRecorded commands must be valid for the queue and allocator.\nReferenced resources must remain alive until GPU execution completes.\nThe recording callback must not close or reset the command list."]
    pub unsafe fn submit<F>(&mut self, index: usize, record: F) -> Result<u64>
    where
        F: FnOnce(&ID3D12GraphicsCommandList),
    {
        if self.failed {
            return Err(Error::from_hresult(E_FAIL));
        }

        let frame = self
            .frames
            .get_mut(index)
            .ok_or_else(|| Error::from_hresult(E_INVALIDARG))?;

        self.failed = true;

        self.queue.wait(frame.fence)?;

        unsafe {
            frame.allocator.Reset()?;

            frame
                .list
                .Reset(&frame.allocator, None::<&ID3D12PipelineState>)?;
        }

        record(&frame.list);

        unsafe {
            frame.list.Close()?;
        }

        let fence = unsafe { self.queue.submit(&[Some(frame.list.cast()?)])? };

        frame.fence = fence;
        self.last_fence = fence;
        self.failed = false;

        Ok(fence)
    }

    pub fn wait_idle(&self) -> Result<()> {
        self.queue.wait(self.last_fence)
    }
}

impl Drop for FrameScheduler<'_> {
    fn drop(&mut self) {
        if self.wait_idle().is_err() {
            self.queue.retain_native_objects();
            std::mem::forget(std::mem::take(&mut self.frames));
        }
    }
}
