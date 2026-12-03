#[path = "fixtures/shader.rs"]
mod shader;

use std::{mem::ManuallyDrop, ptr, slice};

use nativ::{
    buffer::{Heap, create_buffer},
    gpu::Gpu,
    pipeline::GraphicsPipeline,
    queue::Queue,
};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::{Interface, Result, s};

#[test]
#[ignore = "requires a Direct3D 12 hardware adapter"]
fn graphics_render() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    let source = include_bytes!("fixtures/graphics.hlsl");
    let vertex = shader::compile(source, s!("vs_main"), s!("vs_5_1"))?;
    let pixel = shader::compile(source, s!("ps_main"), s!("ps_5_1"))?;

    let format = DXGI_FORMAT_R8G8B8A8_UNORM;
    let pipeline = GraphicsPipeline::new(&gpu.device, &vertex, &pixel, format)?;

    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 64,
        Height: 64,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };

    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    };

    unsafe {
        let mut target = None::<ID3D12Resource>;

        gpu.device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            None,
            &mut target,
        )?;

        let target = target.unwrap();

        let rtv_heap: ID3D12DescriptorHeap =
            gpu.device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: 1,
                    ..Default::default()
                })?;

        let rtv = rtv_heap.GetCPUDescriptorHandleForHeapStart();

        gpu.device.CreateRenderTargetView(&target, None, rtv);

        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();

        let mut size = 0;

        gpu.device.GetCopyableFootprints(
            &desc,
            0,
            1,
            0,
            Some(&mut footprint),
            None,
            None,
            Some(&mut size),
        );

        let readback = create_buffer(&gpu.device, size, Heap::Readback)?;

        let allocator: ID3D12CommandAllocator = gpu
            .device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;

        let list: ID3D12GraphicsCommandList = gpu.device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocator,
            &pipeline.state,
        )?;

        list.SetGraphicsRootSignature(&pipeline.root);

        list.RSSetViewports(&[D3D12_VIEWPORT {
            Width: 64.0,
            Height: 64.0,
            MaxDepth: 1.0,
            ..Default::default()
        }]);

        list.RSSetScissorRects(&[RECT {
            left: 8,
            top: 8,
            right: 56,
            bottom: 56,
        }]);

        list.OMSetRenderTargets(1, Some(&rtv), false, None);

        list.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 1.0], None);

        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        list.DrawInstanced(3, 1, 0, 0);

        let barrier = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: ManuallyDrop::new(Some(target.clone())),
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: D3D12_RESOURCE_STATE_RENDER_TARGET,
                    StateAfter: D3D12_RESOURCE_STATE_COPY_SOURCE,
                }),
            },
        };

        list.ResourceBarrier(slice::from_ref(&barrier));

        let transition = ManuallyDrop::into_inner(barrier.Anonymous.Transition);

        drop(ManuallyDrop::into_inner(transition.pResource));

        let src = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(target.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };

        let dst = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(readback.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: footprint,
            },
        };

        list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);

        drop(ManuallyDrop::into_inner(src.pResource));
        drop(ManuallyDrop::into_inner(dst.pResource));

        list.Close()?;

        let value = queue.submit(&[Some(list.cast()?)])?;
        queue.wait(value)?;

        let range = D3D12_RANGE {
            Begin: 0,
            End: size as usize,
        };

        let mut mapped = ptr::null_mut();

        readback.Map(0, Some(&range), Some(&mut mapped))?;

        let mut pixels = Vec::with_capacity(64 * 64 * 4);
        let pitch = footprint.Footprint.RowPitch as usize;

        for y in 0..64 {
            let offset = footprint.Offset as usize + y * pitch;

            pixels.extend_from_slice(slice::from_raw_parts(
                mapped.cast::<u8>().add(offset),
                64 * 4,
            ));
        }

        readback.Unmap(0, Some(&D3D12_RANGE::default()));

        for y in 0..64 {
            for x in 0..64 {
                let offset = (y * 64 + x) * 4;

                let expected = if (8..56).contains(&x) && (8..56).contains(&y) {
                    [0, 255, 0, 255]
                } else {
                    [0, 0, 0, 255]
                };

                assert_eq!(&pixels[offset..offset + 4], &expected, "Pixel ({x}, {y})");
            }
        }
    }

    Ok(())
}
