use std::mem::ManuallyDrop;

use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMPUTE_PIPELINE_STATE_DESC, D3D12_SHADER_BYTECODE, ID3D12Device, ID3D12PipelineState,
    ID3D12RootSignature,
};
use windows::core::{Error, Result};

pub struct ComputePipeline {
    pub root: ID3D12RootSignature,
    pub state: ID3D12PipelineState,
}

impl ComputePipeline {
    pub fn new(device: &ID3D12Device, shader: &[u8]) -> Result<Self> {
        if shader.is_empty() {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let root: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, shader)? };

        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(root.clone())),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: shader.as_ptr().cast(),
                BytecodeLength: shader.len(),
            },
            ..Default::default()
        };

        let state = unsafe { device.CreateComputePipelineState(&desc) };

        drop(ManuallyDrop::into_inner(desc.pRootSignature));

        Ok(Self {
            root,
            state: state?,
        })
    }
}

pub struct GraphicsPipeline {
    pub root: ID3D12RootSignature,
    pub state: ID3D12PipelineState,
}

impl GraphicsPipeline {
    pub fn new(
        device: &ID3D12Device,
        vertex: &[u8],
        pixel: &[u8],
        format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
    ) -> Result<Self> {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};

        if vertex.is_empty() || pixel.is_empty() || format == DXGI_FORMAT_UNKNOWN {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let root: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, vertex)? };

        let blend = D3D12_RENDER_TARGET_BLEND_DESC {
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_ZERO,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_ZERO,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };

        let stencil = D3D12_DEPTH_STENCILOP_DESC {
            StencilFailOp: D3D12_STENCIL_OP_KEEP,
            StencilDepthFailOp: D3D12_STENCIL_OP_KEEP,
            StencilPassOp: D3D12_STENCIL_OP_KEEP,
            StencilFunc: D3D12_COMPARISON_FUNC_ALWAYS,
        };

        let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
        formats[0] = format;

        let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(root.clone())),
            VS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: vertex.as_ptr().cast(),
                BytecodeLength: vertex.len(),
            },
            PS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: pixel.as_ptr().cast(),
                BytecodeLength: pixel.len(),
            },
            BlendState: D3D12_BLEND_DESC {
                RenderTarget: [blend; 8],
                ..Default::default()
            },
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            },
            DepthStencilState: D3D12_DEPTH_STENCIL_DESC {
                DepthWriteMask: D3D12_DEPTH_WRITE_MASK_ZERO,
                DepthFunc: D3D12_COMPARISON_FUNC_ALWAYS,
                FrontFace: stencil,
                BackFace: stencil,
                ..Default::default()
            },
            SampleMask: u32::MAX,
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            RTVFormats: formats,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };

        let state = unsafe { device.CreateGraphicsPipelineState(&desc) };

        drop(ManuallyDrop::into_inner(desc.pRootSignature));

        Ok(Self {
            root,
            state: state?,
        })
    }
}
