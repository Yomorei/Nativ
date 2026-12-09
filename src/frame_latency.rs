use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{
    E_FAIL, E_INVALIDARG, HANDLE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain3;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::core::{Error, Result};

pub(crate) struct FrameLatency {
    handle: OwnedHandle,
}

impl FrameLatency {
    pub(crate) fn new(chain: &IDXGISwapChain3, maximum: u32) -> Result<Self> {
        if !(1..=16).contains(&maximum) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        unsafe {
            chain.SetMaximumFrameLatency(maximum)?;
        }

        let handle = unsafe { chain.GetFrameLatencyWaitableObject() };

        if handle.is_invalid() {
            return Err(Error::from_hresult(E_FAIL));
        }

        Ok(Self {
            handle: unsafe { OwnedHandle::from_raw_handle(handle.0) },
        })
    }

    pub(crate) fn wait(&self, timeout_ms: u32) -> Result<bool> {
        let handle = HANDLE(self.handle.as_raw_handle());

        match unsafe { WaitForSingleObject(handle, timeout_ms) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            WAIT_FAILED => Err(Error::from_thread()),
            _ => Err(Error::from_hresult(E_FAIL)),
        }
    }
}
