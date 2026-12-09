use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HANDLE};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_FENCE_FLAG_NONE,
    ID3D12CommandList, ID3D12CommandQueue, ID3D12Device, ID3D12Fence,
};
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_REMOVED;
use windows::core::{Error, HRESULT, Result};

pub struct Queue {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    submitted: u64,
    failure: Option<HRESULT>,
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
            failure: None,
        })
    }

    #[doc = "# Safety\nCommand lists must be closed and valid for this queue. Referenced resources and allocators must remain valid until GPU execution completes."]
    pub unsafe fn submit(&mut self, lists: &[Option<ID3D12CommandList>]) -> Result<u64> {
        self.ensure_healthy()?;

        if u32::try_from(lists.len()).is_err() || lists.iter().any(Option::is_none) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        let value = self
            .submitted
            .checked_add(1)
            .filter(|&value| value != u64::MAX)
            .ok_or_else(|| Error::from_hresult(E_FAIL))?;

        unsafe {
            if !lists.is_empty() {
                self.queue.ExecuteCommandLists(lists);
            }
            let result = self.queue.Signal(&self.fence, value);
            self.finish_submission(value, result)?;
        }

        Ok(value)
    }

    fn ensure_healthy(&self) -> Result<()> {
        match self.failure {
            Some(code) => Err(Error::from_hresult(code)),
            None => Ok(()),
        }
    }

    fn finish_submission(&mut self, value: u64, result: Result<()>) -> Result<()> {
        match result {
            Ok(()) => {
                self.submitted = value;
                Ok(())
            }
            Err(error) => {
                self.failure = Some(error.code());
                Err(error)
            }
        }
    }

    pub fn completed_value(&self) -> Result<u64> {
        self.ensure_healthy()?;

        let value = unsafe { self.fence.GetCompletedValue() };

        if value == u64::MAX {
            return Err(Error::from_hresult(DXGI_ERROR_DEVICE_REMOVED));
        }

        Ok(value)
    }

    pub fn is_complete(&self, value: u64) -> Result<bool> {
        if value > self.submitted {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        Ok(self.completed_value()? >= value)
    }

    pub fn wait(&self, value: u64) -> Result<()> {
        if self.is_complete(value)? {
            return Ok(());
        }

        unsafe {
            self.fence.SetEventOnCompletion(value, HANDLE::default())?;
        }

        if !self.is_complete(value)? {
            return Err(Error::from_hresult(E_FAIL));
        }

        Ok(())
    }
}

impl Queue {
    pub(crate) fn retain_native_objects(&self) {
        std::mem::forget((self.queue.clone(), self.fence.clone()));
    }

    pub fn raw(&self) -> &ID3D12CommandQueue {
        &self.queue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::Gpu;

    #[test]
    #[ignore = "requires Direct3D 12 hardware"]
    fn reject_null_submission() -> Result<()> {
        let gpu = Gpu::new()?;
        let mut queue = Queue::new(&gpu.device)?;

        let error = unsafe { queue.submit(&[None]) }.unwrap_err();

        assert_eq!(error.code(), E_INVALIDARG);
        assert_eq!(queue.submitted, 0);
        assert!(queue.failure.is_none());

        let fence = unsafe { queue.submit(&[]) }?;

        assert_eq!(fence, 1);

        queue.wait(fence)?;

        assert!(queue.is_complete(fence)?);

        Ok(())
    }

    #[test]
    #[ignore = "requires Direct3D 12 hardware"]
    fn reject_failed_queue() -> Result<()> {
        let gpu = Gpu::new()?;
        let mut queue = Queue::new(&gpu.device)?;

        assert!(queue.is_complete(0)?);

        let error = queue
            .finish_submission(1, Err(Error::from_hresult(E_FAIL)))
            .unwrap_err();

        assert_eq!(error.code(), E_FAIL);
        assert_eq!(queue.submitted, 0);
        assert_eq!(queue.failure, Some(E_FAIL));

        assert_eq!(queue.completed_value().unwrap_err().code(), E_FAIL,);

        assert_eq!(queue.wait(0).unwrap_err().code(), E_FAIL,);

        assert_eq!(unsafe { queue.submit(&[]) }.unwrap_err().code(), E_FAIL,);

        Ok(())
    }
}
