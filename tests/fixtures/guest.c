#include "../../include/nativ.h"

_Static_assert(sizeof(void *) == 8, "Requires x64");
_Static_assert(sizeof(nativ_host_api) == 48, "Invalid ABI size");
_Static_assert(offsetof(nativ_host_api, page_size) == 0, "Invalid offset");
_Static_assert(offsetof(nativ_host_api, counter_frequency) == 8, "Invalid offset");
_Static_assert(offsetof(nativ_host_api, counter) == 16, "Invalid offset");
_Static_assert(offsetof(nativ_host_api, context) == 24, "Invalid offset");
_Static_assert(offsetof(nativ_host_api, allocate_pages) == 32, "Invalid offset");
_Static_assert(offsetof(nativ_host_api, release_pages) == 40, "Invalid offset");

__declspec(dllexport)
int32_t __stdcall nativ_entry(const nativ_host_api *host)
{
    if (!host || !host->context)
        return 1;

    if (!host->page_size || host->counter_frequency <= 0)
        return 2;

    if (!host->counter || !host->allocate_pages || !host->release_pages)
        return 3;

    int64_t start = host->counter();
    size_t size = host->page_size + 1;

    if (host->allocate_pages(host->context, 0))
        return 4;

    uint8_t *memory = host->allocate_pages(host->context, size);

    if (!memory)
        return 5;

    if ((uintptr_t)memory % host->page_size != 0)
        return 6;

    for (size_t i = 0; i < size; ++i) {
        if (memory[i] != 0)
            return 7;

        memory[i] = (uint8_t)(i % 251);
    }

    for (size_t i = 0; i < size; ++i) {
        if (memory[i] != (uint8_t)(i % 251))
            return 8;
    }

    if (host->release_pages(host->context, memory + 1) != -1)
        return 9;

    if (host->release_pages(host->context, memory) != 0)
        return 10;

    if (host->release_pages(host->context, NULL) != -1)
        return 11;

    int64_t end = host->counter();

    if (start < 0 || end < start)
        return 12;

    return 0;
}

#define COBJMACROS
#include "../../include/nativ_graphics.h"
#include <string.h>

_Static_assert(sizeof(nativ_graphics_host_v1) == 32, "Invalid graphics ABI size");
_Static_assert(offsetof(nativ_graphics_host_v1, context) == 8, "Invalid offset");
_Static_assert(offsetof(nativ_graphics_host_v1, create_upload_buffer) == 16, "Invalid offset");

_Static_assert(offsetof(nativ_graphics_host_v1, copy_to_readback) == 24, "Invalid offset");

static int32_t verify_gpu_copy(
    const nativ_graphics_host_v1 *host,
    ID3D12Resource *source
)
{
    if (!host->copy_to_readback)
        return 30;

    ID3D12Resource *readback = NULL;

    HRESULT hr = host->copy_to_readback(
        host->context, source, 4097, &readback
    );

    if (hr != E_INVALIDARG || readback != NULL)
        return 31;

    hr = host->copy_to_readback(
        host->context, NULL, 4096, &readback
    );

    if (hr != E_INVALIDARG || readback != NULL)
        return 32;

    hr = host->copy_to_readback(
        host->context, source, 4096, &readback
    );

    if (FAILED(hr) || !readback)
        return 33;

    D3D12_RANGE read_range = {0, 4096};
    void *mapped = NULL;

    hr = ID3D12Resource_Map(
        readback, 0, &read_range, &mapped
    );

    if (FAILED(hr) || !mapped) {
        ID3D12Resource_Release(readback);
        return 34;
    }

    int32_t result = 0;
    const uint8_t *bytes = (const uint8_t *)mapped;

    for (size_t i = 0; i < 4096; ++i) {
        if (bytes[i] != (uint8_t)(i % 251)) {
            result = 35;
            break;
        }
    }

    D3D12_RANGE written_range = {0, 0};

    ID3D12Resource_Unmap(readback, 0, &written_range);
    ID3D12Resource_Release(readback);

    return result;
}

__declspec(dllexport)
int32_t __stdcall nativ_graphics_entry_v1(
    const nativ_graphics_host_v1 *host
)
{
    if (!host ||
        host->version != NATIV_GRAPHICS_ABI_VERSION ||
        host->struct_size < sizeof(nativ_graphics_host_v1))
        return 20;

    if (!host->context || !host->create_upload_buffer)
        return 21;

    ID3D12Resource *resource = NULL;

    HRESULT hr = host->create_upload_buffer(
        host->context, 0, &resource
    );

    if (hr != E_INVALIDARG || resource != NULL)
        return 22;

    hr = host->create_upload_buffer(
        host->context, 4096, NULL
    );

    if (hr != E_POINTER)
        return 23;

    hr = host->create_upload_buffer(
        host->context, 4096, &resource
    );

    if (FAILED(hr) || !resource)
        return 24;

    if (!ID3D12Resource_GetGPUVirtualAddress(resource)) {
        ID3D12Resource_Release(resource);
        return 25;
    }

    void *mapped = NULL;
    D3D12_RANGE read_range = {0, 0};

    hr = ID3D12Resource_Map(
        resource, 0, &read_range, &mapped
    );

    if (FAILED(hr) || !mapped) {
        ID3D12Resource_Release(resource);
        return 26;
    }

    for (size_t i = 0; i < 4096; ++i)
        ((uint8_t *)mapped)[i] = (uint8_t)(i % 251);

    D3D12_RANGE written_range = {0, 4096};

    ID3D12Resource_Unmap(resource, 0, &written_range);

    int32_t result = verify_gpu_copy(host, resource);

    ID3D12Resource_Release(resource);

    return result;
}
