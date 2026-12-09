#include <windows.h>
#include <d3d12.h>
#include <wrl/client.h>

#include <bit>
#include <cstdint>
#include <cstdio>
#include <cstdlib>

extern "C" {
#include "../../include/nativ_graphics.h"
}

#include "translated_shader.h"

using Microsoft::WRL::ComPtr;

static constexpr UINT element_count = 256;
static constexpr UINT64 buffer_size =
    element_count * sizeof(uint32_t);

static void check(HRESULT result, const char *operation)
{
    if (FAILED(result)) {
        std::fprintf(
            stderr,
            "%s failed: 0x%08lX\n",
            operation,
            static_cast<unsigned long>(result)
        );

        std::fflush(stderr);
        ExitProcess(EXIT_FAILURE);
    }
}

static ComPtr<ID3D12Resource> create_buffer(
    ID3D12Device *device,
    D3D12_HEAP_TYPE type,
    D3D12_RESOURCE_FLAGS flags,
    D3D12_RESOURCE_STATES state
)
{
    D3D12_HEAP_PROPERTIES heap{};
    heap.Type = type;
    heap.CreationNodeMask = 1;
    heap.VisibleNodeMask = 1;

    D3D12_RESOURCE_DESC description{};
    description.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
    description.Width = buffer_size;
    description.Height = 1;
    description.DepthOrArraySize = 1;
    description.MipLevels = 1;
    description.SampleDesc.Count = 1;
    description.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    description.Flags = flags;

    ComPtr<ID3D12Resource> resource;

    check(
        device->CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &description,
            state,
            nullptr,
            IID_PPV_ARGS(resource.GetAddressOf())
        ),
        "CreateCommittedResource"
    );

    return resource;
}

int main()
{
    ComPtr<ID3D12Device> device;

    check(
        nativ_create_device(device.GetAddressOf()),
        "nativ_create_device"
    );

    ComPtr<ID3D12RootSignature> root;

    check(
        device->CreateRootSignature(
            0,
            g_shader,
            sizeof(g_shader),
            IID_PPV_ARGS(root.GetAddressOf())
        ),
        "CreateRootSignature"
    );

    D3D12_COMPUTE_PIPELINE_STATE_DESC pipeline_desc{};
    pipeline_desc.pRootSignature = root.Get();
    pipeline_desc.CS.pShaderBytecode = g_shader;
    pipeline_desc.CS.BytecodeLength = sizeof(g_shader);

    ComPtr<ID3D12PipelineState> pipeline;

    check(
        device->CreateComputePipelineState(
            &pipeline_desc,
            IID_PPV_ARGS(pipeline.GetAddressOf())
        ),
        "CreateComputePipelineState"
    );

    auto storage = create_buffer(
        device.Get(),
        D3D12_HEAP_TYPE_DEFAULT,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS
    );

    auto readback = create_buffer(
        device.Get(),
        D3D12_HEAP_TYPE_READBACK,
        D3D12_RESOURCE_FLAG_NONE,
        D3D12_RESOURCE_STATE_COPY_DEST
    );

    D3D12_COMMAND_QUEUE_DESC queue_desc{};
    queue_desc.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;

    ComPtr<ID3D12CommandQueue> queue;

    check(
        device->CreateCommandQueue(
            &queue_desc,
            IID_PPV_ARGS(queue.GetAddressOf())
        ),
        "CreateCommandQueue"
    );

    ComPtr<ID3D12CommandAllocator> allocator;

    check(
        device->CreateCommandAllocator(
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            IID_PPV_ARGS(allocator.GetAddressOf())
        ),
        "CreateCommandAllocator"
    );

    ComPtr<ID3D12GraphicsCommandList> commands;

    check(
        device->CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            allocator.Get(),
            pipeline.Get(),
            IID_PPV_ARGS(commands.GetAddressOf())
        ),
        "CreateCommandList"
    );

    ComPtr<ID3D12Fence> fence;

    check(
        device->CreateFence(
            0,
            D3D12_FENCE_FLAG_NONE,
            IID_PPV_ARGS(fence.GetAddressOf())
        ),
        "CreateFence"
    );

    commands->SetComputeRootSignature(root.Get());

    commands->SetComputeRootUnorderedAccessView(
        0,
        storage->GetGPUVirtualAddress()
    );

    commands->Dispatch(element_count / 64, 1, 1);

    D3D12_RESOURCE_BARRIER barrier{};
    barrier.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    barrier.Transition.pResource = storage.Get();
    barrier.Transition.Subresource =
        D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    barrier.Transition.StateBefore =
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    barrier.Transition.StateAfter =
        D3D12_RESOURCE_STATE_COPY_SOURCE;

    commands->ResourceBarrier(1, &barrier);

    commands->CopyBufferRegion(
        readback.Get(),
        0,
        storage.Get(),
        0,
        buffer_size
    );

    check(commands->Close(), "Close command list");

    ID3D12CommandList *lists[] = {commands.Get()};

    queue->ExecuteCommandLists(1, lists);

    check(queue->Signal(fence.Get(), 1), "Signal");

    check(
        fence->SetEventOnCompletion(1, nullptr),
        "SetEventOnCompletion"
    );

    const UINT64 completed = fence->GetCompletedValue();

    if (completed == UINT64_MAX || completed < 1)
        check(E_FAIL, "GPU execution completion");

    const D3D12_RANGE range{0, buffer_size};
    const D3D12_RANGE empty{0, 0};

    void *mapped = nullptr;

    check(
        readback->Map(0, &range, &mapped),
        "Map readback"
    );

    const auto *values =
        static_cast<const uint32_t *>(mapped);

    UINT verified = 0;

    for (UINT i = 0; i < element_count; ++i) {
        const float a = static_cast<float>(i) * 0.25f + 1.0f;
        const float expected = (a + 1.5f) * 0.5f + 0.75f;

        if (values[i] != std::bit_cast<uint32_t>(expected)) {
            std::fprintf(stderr, "Result mismatch at %u\n", i);
            readback->Unmap(0, &empty);
            return EXIT_FAILURE;
        }

        ++verified;
    }

    readback->Unmap(0, &empty);

    std::printf("Device: nativ.dll\n");
    std::printf("Shader bytecode: %zu bytes\n", sizeof(g_shader));
    std::printf("GPU results verified: %u/%u\n", verified, element_count);

    return EXIT_SUCCESS;
}