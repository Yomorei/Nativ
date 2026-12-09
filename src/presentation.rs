use windows::Win32::Foundation::{E_INVALIDARG, HWND};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Error, Interface, Result};

use crate::{frame_latency::FrameLatency, queue::Queue};

pub const BUFFER_COUNT: u32 = 2;
pub const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

pub struct Presentation {
    latency: Option<FrameLatency>,
    chain: IDXGISwapChain3,
    tearing: bool,
}

impl Presentation {
    #[doc = "# Safety\nThe window must remain valid throughout the swap chain's lifetime.\nThe queue must be a direct command queue."]
    pub unsafe fn new(queue: &Queue, window: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe { Self::create(queue, window, width, height, None) }
    }

    #[doc = "# Safety\nThe window must remain valid throughout the swap chain's lifetime.\nThe queue must be a direct command queue."]
    pub unsafe fn new_with_frame_latency(
        queue: &Queue,
        window: HWND,
        width: u32,
        height: u32,
        maximum: u32,
    ) -> Result<Self> {
        if !(1..=16).contains(&maximum) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        unsafe { Self::create(queue, window, width, height, Some(maximum)) }
    }

    unsafe fn create(
        queue: &Queue,
        window: HWND,
        width: u32,
        height: u32,
        maximum_latency: Option<u32>,
    ) -> Result<Self> {
        if window.0.is_null() || width == 0 || height == 0 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let factory: IDXGIFactory4 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))? };

        let tearing = factory.cast::<IDXGIFactory5>().is_ok_and(|factory| {
            let mut supported = 0i32;

            unsafe {
                factory.CheckFeatureSupport(
                    DXGI_FEATURE_PRESENT_ALLOW_TEARING,
                    std::ptr::from_mut(&mut supported).cast(),
                    std::mem::size_of_val(&supported) as u32,
                )
            }
            .is_ok()
                && supported != 0
        });

        let mut flags = 0u32;

        if tearing {
            flags |= DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32;
        }

        if maximum_latency.is_some() {
            flags |= DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32;
        }

        let description = DXGI_SWAP_CHAIN_DESC1 {
            Flags: flags,
            Width: width,
            Height: height,
            Format: FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: BUFFER_COUNT,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };

        let chain = unsafe {
            factory.CreateSwapChainForHwnd(
                queue.raw(),
                window,
                &description,
                None,
                None::<&IDXGIOutput>,
            )?
        };

        unsafe {
            factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER)?;
        }

        let chain: IDXGISwapChain3 = chain.cast()?;

        let latency = maximum_latency
            .map(|maximum| FrameLatency::new(&chain, maximum))
            .transpose()?;

        Ok(Self {
            latency,
            chain,
            tearing,
        })
    }

    pub fn wait_for_frame(&self, timeout_ms: u32) -> Result<bool> {
        self.latency
            .as_ref()
            .ok_or_else(|| Error::from_hresult(DXGI_ERROR_INVALID_CALL))?
            .wait(timeout_ms)
    }

    #[doc = "# Safety\nAll GPU work referencing existing back buffers must be complete.\nExisting back buffer references must have been released."]
    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let description = unsafe { self.chain.GetDesc1()? };

        if description.Width == width && description.Height == height {
            return Ok(());
        }

        unsafe {
            self.chain.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(description.Flags as i32),
            )
        }
    }

    pub fn current_index(&self) -> u32 {
        unsafe { self.chain.GetCurrentBackBufferIndex() }
    }

    pub fn buffer(&self, index: u32) -> Result<ID3D12Resource> {
        if index >= BUFFER_COUNT {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        unsafe { self.chain.GetBuffer(index) }
    }

    #[doc = "# Safety\nThe current back buffer must be in the PRESENT resource state\nand all required rendering commands must have been submitted."]
    pub unsafe fn present(&self) -> Result<()> {
        unsafe { self.present_interval(1) }
    }
}

impl Presentation {
    pub fn supports_tearing(&self) -> bool {
        self.tearing
    }

    #[doc = "# Safety\nThe current back buffer must be ready for presentation. Unsynchronized presentation requires windowed mode."]
    pub unsafe fn present_with_vsync(&self, vsync: bool) -> Result<()> {
        unsafe { self.present_interval(u32::from(vsync)) }
    }

    #[doc = "# Safety\nThe current back buffer must be ready for presentation.\nInterval zero requires windowed mode."]
    pub unsafe fn present_interval(&self, interval: u32) -> Result<()> {
        let flags = match interval {
            0 if self.tearing => DXGI_PRESENT_ALLOW_TEARING,
            0 => return Err(Error::from_hresult(DXGI_ERROR_UNSUPPORTED)),
            1..=4 => DXGI_PRESENT(0),
            _ => return Err(Error::from_hresult(E_INVALIDARG)),
        };

        unsafe { self.chain.Present(interval, flags).ok() }
    }
}
