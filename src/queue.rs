use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HANDLE};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_FENCE_FLAG_NONE,
    ID3D12CommandList, ID3D12CommandQueue, ID3D12Device, ID3D12Fence,
};
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_REMOVED;
use windows::core::{Error, Result};

pub struct Queue {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    submitted: u64,
}

impl Queue {
    pub fn new(device: &ID3D12Device) -> Result<Self> {
        let desc = D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        };

        let queue = unsafe { device.CreateCommandQueue(&desc)? };
        let fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };

        Ok(Self {
            queue,
            fence,
            submitted: 0,
        })
    }

    // Tad important :3
    // Command lists must be closed and valid for this queue.
    // Referenced resources and allocators must remain valid until execution completes :)
    #[allow(clippy::missing_safety_doc)]
    pub unsafe fn submit(&mut self, lists: &[Option<ID3D12CommandList>]) -> Result<u64> {
        let value = self
            .submitted
            .checked_add(1)
            .filter(|&value| value != u64::MAX)
            .ok_or_else(|| Error::from_hresult(E_FAIL))?;

        unsafe {
            self.queue.ExecuteCommandLists(lists);
            self.queue.Signal(&self.fence, value)?;
        }

        self.submitted = value;

        Ok(value)
    }

    pub fn wait(&self, value: u64) -> Result<()> {
        if value > self.submitted {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        if unsafe { self.fence.GetCompletedValue() } < value {
            unsafe {
                self.fence.SetEventOnCompletion(value, HANDLE::default())?;
            }
        }

        if unsafe { self.fence.GetCompletedValue() } == u64::MAX {
            return Err(Error::from_hresult(DXGI_ERROR_DEVICE_REMOVED));
        }

        Ok(())
    }
}
