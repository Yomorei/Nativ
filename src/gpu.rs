use std::mem::size_of;
use windows::Win32::Graphics::{
    Direct3D::D3D_FEATURE_LEVEL_12_0,
    Direct3D12::{
        D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5, D3D12CreateDevice,
        ID3D12Device,
    },
    Dxgi::{
        CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
        DXGI_ERROR_NOT_FOUND, DXGI_ERROR_UNSUPPORTED, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        IDXGIAdapter1, IDXGIFactory6,
    },
};
use windows::core::{Error, Result};

pub struct Gpu {
    pub device: ID3D12Device,
    pub name: String,
    pub memory: usize,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))? };

        let mut failure = None;

        for index in 0.. {
            let adapter: IDXGIAdapter1 = match unsafe {
                factory.EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
            } {
                Ok(adapter) => adapter,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => return Err(error),
            };

            let desc = unsafe { adapter.GetDesc1()? };

            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }

            let mut device = None::<ID3D12Device>;

            if let Err(error) =
                unsafe { D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device) }
            {
                failure = Some(error);
                continue;
            }

            if let Some(device) = device {
                let name = String::from_utf16_lossy(&desc.Description);

                return Ok(Self {
                    device,
                    name: name.trim_end_matches('\0').to_owned(),
                    memory: desc.DedicatedVideoMemory,
                });
            }
        }

        Err(failure.unwrap_or_else(|| Error::from_hresult(DXGI_ERROR_UNSUPPORTED)))
    }

    pub fn raytracing_tier(&self) -> Result<i32> {
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();

        unsafe {
            self.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS5,
                (&mut options as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS5).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>() as u32,
            )?;
        }

        Ok(options.RaytracingTier.0)
    }
}
