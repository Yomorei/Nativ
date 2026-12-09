use std::mem::ManuallyDrop;

use nativ::{
    frame::FrameScheduler,
    gpu::Gpu,
    presentation::{BUFFER_COUNT, FORMAT, Presentation},
    queue::Queue,
};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn transition(
    list: &ID3D12GraphicsCommandList,
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: ManuallyDrop::new(Some(resource.clone())),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    };

    unsafe {
        list.ResourceBarrier(std::slice::from_ref(&barrier));

        let transition = ManuallyDrop::into_inner(barrier.Anonymous.Transition);

        drop(ManuallyDrop::into_inner(transition.pResource));
    }
}

#[test]
#[ignore = "requires an interactive desktop and Direct3D 12 hardware"]
fn presentation_render() -> Result<()> {
    render_with_latency(None)?;
    render_with_latency(Some(1))
}

fn render_with_latency(maximum_latency: Option<u32>) -> Result<()> {
    let window = Window(unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Nativ"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            100,
            100,
            640,
            480,
            None,
            None,
            None,
            None,
        )?
    });

    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    assert!(
        unsafe { Presentation::new_with_frame_latency(&queue, window.0, 640, 480, 0,) }.is_err()
    );

    let presentation = unsafe {
        match maximum_latency {
            Some(maximum) => {
                Presentation::new_with_frame_latency(&queue, window.0, 640, 480, maximum)?
            }
            None => Presentation::new(&queue, window.0, 640, 480)?,
        }
    };

    if maximum_latency.is_none() {
        assert!(presentation.wait_for_frame(0).is_err());
    }

    println!("Maximum frame latency: {maximum_latency:?}");

    assert!(presentation.buffer(BUFFER_COUNT).is_err());

    let mut frames = Vec::new();

    for index in 0..BUFFER_COUNT {
        let buffer = presentation.buffer(index)?;
        let description = unsafe { buffer.GetDesc() };

        assert_eq!(description.Width, 640);
        assert_eq!(description.Height, 480);
        assert_eq!(description.Format, FORMAT);

        let heap: ID3D12DescriptorHeap = unsafe {
            gpu.device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: 1,
                    ..Default::default()
                })?
        };

        let handle = unsafe { heap.GetCPUDescriptorHandleForHeapStart() };

        unsafe {
            gpu.device.CreateRenderTargetView(&buffer, None, handle);
        }

        frames.push((buffer, heap, handle));
    }

    let mut scheduler = FrameScheduler::new(&gpu.device, &mut queue)?;

    assert!(unsafe { scheduler.submit(BUFFER_COUNT as usize, |_| {}) }.is_err());

    println!("Tearing supported: {}", presentation.supports_tearing());

    for vsync in [true, false] {
        if !vsync && !presentation.supports_tearing() {
            continue;
        }

        let start = std::time::Instant::now();
        let mut submitted = 0u32;
        let mut previous_fence = 0u64;

        let result = (|| -> Result<()> {
            for frame in 0..120 {
                if maximum_latency.is_some() && !presentation.wait_for_frame(5000)? {
                    return Err(windows::core::Error::new(
                        windows::Win32::Foundation::E_FAIL,
                        "Timed out waiting for frame readiness",
                    ));
                }
                let mut message = MSG::default();

                unsafe {
                    while PeekMessageW(&mut message, Some(window.0), 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }

                let index = presentation.current_index() as usize;
                let (buffer, _, handle) = &frames[index];

                let phase = frame as f32 / 119.0;
                let color = [phase, 0.2, 1.0 - phase, 1.0];

                let fence = unsafe {
                    scheduler.submit(index, |list| {
                        transition(
                            list,
                            buffer,
                            D3D12_RESOURCE_STATE_PRESENT,
                            D3D12_RESOURCE_STATE_RENDER_TARGET,
                        );

                        list.ClearRenderTargetView(*handle, &color, None);

                        transition(
                            list,
                            buffer,
                            D3D12_RESOURCE_STATE_RENDER_TARGET,
                            D3D12_RESOURCE_STATE_PRESENT,
                        );
                    })?
                };

                assert!(fence > previous_fence);
                previous_fence = fence;

                unsafe {
                    presentation.present_with_vsync(vsync)?;
                }

                submitted += 1;
            }

            Ok(())
        })();

        scheduler.wait_idle()?;
        result?;

        assert_eq!(submitted, 120);

        let elapsed = start.elapsed().as_secs_f64();

        println!(
            "VSync: {vsync} | Frames: {submitted} | Mean frame interval: {:.3} ms | Present calls/s: {:.2}",
            elapsed * 1000.0 / f64::from(submitted),
            f64::from(submitted) / elapsed,
        );
    }

    Ok(())
}

#[test]
#[ignore = "requires an interactive desktop and Direct3D 12 hardware"]
fn presentation_resize() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut queue = Queue::new(&gpu.device)?;

    for latency in [None, Some(1)] {
        let window = Window(unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Nativ"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                100,
                100,
                640,
                480,
                None,
                None,
                None,
                None,
            )?
        });

        let mut presentation = unsafe {
            match latency {
                Some(maximum) => {
                    Presentation::new_with_frame_latency(&queue, window.0, 640, 480, maximum)?
                }
                None => Presentation::new(&queue, window.0, 640, 480)?,
            }
        };

        let tearing = presentation.supports_tearing();

        assert!(unsafe { presentation.resize(0, 480) }.is_err());
        assert!(unsafe { presentation.resize(640, 0) }.is_err());

        for (width, height) in [(640, 480), (1280, 720), (1920, 1080), (640, 480)] {
            unsafe {
                presentation.resize(width, height)?;
            }

            for index in 0..BUFFER_COUNT {
                let buffer = presentation.buffer(index)?;
                let description = unsafe { buffer.GetDesc() };

                assert_eq!(description.Width, u64::from(width));
                assert_eq!(description.Height, height);
                assert_eq!(description.Format, FORMAT);
            }

            assert!(presentation.current_index() < BUFFER_COUNT);
            assert_eq!(presentation.supports_tearing(), tearing);

            assert!(unsafe { presentation.present_interval(5) }.is_err());

            let heap: ID3D12DescriptorHeap = unsafe {
                gpu.device
                    .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                        NumDescriptors: 1,
                        ..Default::default()
                    })?
            };

            let handle = unsafe { heap.GetCPUDescriptorHandleForHeapStart() };

            let mut scheduler = FrameScheduler::new(&gpu.device, &mut queue)?;

            for interval in 0..=4 {
                if interval == 0 && !tearing {
                    continue;
                }

                let mut message = MSG::default();

                unsafe {
                    while PeekMessageW(&mut message, Some(window.0), 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }

                if latency.is_some() {
                    assert!(presentation.wait_for_frame(5000)?);
                }

                let index = presentation.current_index();
                let buffer = presentation.buffer(index)?;

                unsafe {
                    gpu.device.CreateRenderTargetView(&buffer, None, handle);

                    scheduler.submit(index as usize, |list| {
                        transition(
                            list,
                            &buffer,
                            D3D12_RESOURCE_STATE_PRESENT,
                            D3D12_RESOURCE_STATE_RENDER_TARGET,
                        );

                        list.ClearRenderTargetView(
                            handle,
                            &[interval as f32 / 4.0, 0.2, 0.8, 1.0],
                            None,
                        );

                        transition(
                            list,
                            &buffer,
                            D3D12_RESOURCE_STATE_RENDER_TARGET,
                            D3D12_RESOURCE_STATE_PRESENT,
                        );
                    })?;
                }

                let result = unsafe { presentation.present_interval(interval) };

                scheduler.wait_idle()?;
                result?;
            }

            println!("Rendering after resize verified: {width}x{height}");

            println!("Presentation: {width}x{height} | Frame latency: {latency:?}");
        }
    }

    Ok(())
}
