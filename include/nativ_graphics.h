#ifndef NATIV_GRAPHICS_H
#define NATIV_GRAPHICS_H

#include <stdint.h>
#include <d3d12.h>

#define NATIV_GRAPHICS_ABI_VERSION 1u

typedef struct nativ_graphics_host_v1 {
    uint32_t version;
    uint32_t struct_size;
    const void *context;

    HRESULT (__stdcall *create_upload_buffer)(
        const void *,
        uint64_t,
        ID3D12Resource **
    );
    HRESULT (__stdcall *copy_to_readback)(
        const void *,
        ID3D12Resource *,
        uint64_t,
        ID3D12Resource **
    );
} nativ_graphics_host_v1;

typedef int32_t (__stdcall *nativ_graphics_entry_v1_fn)(
    const nativ_graphics_host_v1 *
);

#ifdef __cplusplus
extern "C" {
#endif

__declspec(dllimport)
HRESULT __stdcall nativ_create_device(ID3D12Device **output);

__declspec(dllimport)
HRESULT __stdcall nativ_create_upload_buffer(
    ID3D12Device *device,
    uint64_t size,
    ID3D12Resource **output
);

__declspec(dllimport)
HRESULT __stdcall nativ_copy_to_readback(
    ID3D12Device *device,
    ID3D12Resource *source,
    uint64_t size,
    ID3D12Resource **output
);

#ifdef __cplusplus
}
#endif

#endif
