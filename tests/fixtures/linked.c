#define COBJMACROS
#include <Windows.h>
#include "../../include/nativ_graphics.h"

static int verify_transfer(ID3D12Device *device)
{
    ID3D12Resource *upload = NULL;
    ID3D12Resource *readback = NULL;
    void *mapped = NULL;
    D3D12_RANGE empty = {0, 0};
    D3D12_RANGE range = {0, 4096};
    int result = 0;

    HRESULT hr = nativ_create_upload_buffer(device, 0, &upload);

    if (hr != E_INVALIDARG || upload != NULL)
        return 5;

    hr = nativ_create_upload_buffer(device, 4096, &upload);

    if (FAILED(hr) || !upload)
        return 6;

    hr = ID3D12Resource_Map(upload, 0, &empty, &mapped);

    if (FAILED(hr) || !mapped) {
        result = 7;
        goto cleanup;
    }

    for (size_t i = 0; i < 4096; ++i)
        ((uint8_t *)mapped)[i] = (uint8_t)(i % 251);

    ID3D12Resource_Unmap(upload, 0, &range);

    hr = nativ_copy_to_readback(device, upload, 4097, &readback);

    if (hr != E_INVALIDARG || readback != NULL) {
        result = 8;
        goto cleanup;
    }

    hr = nativ_copy_to_readback(device, upload, 4096, &readback);

    if (FAILED(hr) || !readback) {
        result = 9;
        goto cleanup;
    }

    mapped = NULL;
    hr = ID3D12Resource_Map(readback, 0, &range, &mapped);

    if (FAILED(hr) || !mapped) {
        result = 10;
        goto cleanup;
    }

    for (size_t i = 0; i < 4096; ++i) {
        if (((const uint8_t *)mapped)[i] != (uint8_t)(i % 251)) {
            result = 11;
            break;
        }
    }

    ID3D12Resource_Unmap(readback, 0, &empty);

cleanup:
    if (readback)
        ID3D12Resource_Release(readback);

    ID3D12Resource_Release(upload);

    return result;
}

int main(void)
{
    if (nativ_create_device(NULL) != E_POINTER)
        return 1;

    ID3D12Device *device = NULL;
    HRESULT hr = nativ_create_device(&device);

    if (FAILED(hr) || !device)
        return 2;

    if (!ID3D12Device_GetNodeCount(device)) {
        ID3D12Device_Release(device);
        return 3;
    }

    D3D12_COMMAND_QUEUE_DESC desc = {0};
    desc.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;

    ID3D12CommandQueue *queue = NULL;

    hr = ID3D12Device_CreateCommandQueue(
        device,
        &desc,
        &IID_ID3D12CommandQueue,
        (void **)&queue
    );

    if (FAILED(hr) || !queue) {
        ID3D12Device_Release(device);
        return 4;
    }

    int result = verify_transfer(device);

    ID3D12CommandQueue_Release(queue);
    ID3D12Device_Release(device);

    return result;
}