#include <Windows.h>
#include <XGameRuntimeInit.h>
#include <XTaskQueue.h>

#include <atomic>
#include <cstdio>
#include <cstdlib>

#include "../../include/nativ.h"

struct TaskState {
    const nativ_host_api* host;
    XTaskQueueHandle queue;
    HANDLE completed;
    std::atomic<int32_t> result;
};

static void CALLBACK complete(void* context, bool canceled)
{
    auto& state = *static_cast<TaskState*>(context);

    if (canceled)
        state.result.store(20);

    SetEvent(state.completed);
}

static void CALLBACK work(void* context, bool canceled)
{
    auto& state = *static_cast<TaskState*>(context);
    const auto* host = state.host;

    int32_t result = 0;

    if (canceled) {
        result = 21;
    } else {
        const size_t size = host->page_size;
        uint8_t* memory = host->allocate_pages(host->context, size);

        if (!memory) {
            result = 22;
        } else {
            for (size_t i = 0; i < size; ++i)
                memory[i] = static_cast<uint8_t>(i % 251);

            for (size_t i = 0; i < size; ++i) {
                if (memory[i] != static_cast<uint8_t>(i % 251)) {
                    result = 23;
                    break;
                }
            }

            if (host->release_pages(host->context, memory) != 0)
                result = 24;
        }
    }

    state.result.store(result);

    HRESULT hr = XTaskQueueSubmitCallback(
        state.queue,
        XTaskQueuePort::Completion,
        &state,
        complete
    );

    if (FAILED(hr)) {
        state.result.store(25);
        SetEvent(state.completed);
    }
}

extern "C" __declspec(dllexport)
int32_t __stdcall nativ_entry(const nativ_host_api* host)
{
    if (!host || !host->context || !host->page_size)
        return 1;

    HRESULT hr = XGameRuntimeInitialize();

    if (FAILED(hr)) {
        std::printf(
            "Gaming Runtime initialization failed: 0x%08lX\n",
            static_cast<unsigned long>(hr)
        );
        return 2;
    }

    XTaskQueueHandle queue = nullptr;

    hr = XTaskQueueCreate(
        XTaskQueueDispatchMode::ThreadPool,
        XTaskQueueDispatchMode::ThreadPool,
        &queue
    );

    if (FAILED(hr)) {
        XGameRuntimeUninitialize();
        return 3;
    }

    HANDLE event = CreateEventW(nullptr, TRUE, FALSE, nullptr);

    if (!event) {
        XTaskQueueCloseHandle(queue);
        XGameRuntimeUninitialize();
        return 4;
    }

    TaskState state{host, queue, event, 0};

    hr = XTaskQueueSubmitCallback(
        queue,
        XTaskQueuePort::Work,
        &state,
        work
    );

    int32_t result = 0;

    if (FAILED(hr)) {
        result = 5;
    } else if (WaitForSingleObject(event, 5000) != WAIT_OBJECT_0) {
        result = 6;
    } else {
        result = state.result.load();
    }

    hr = XTaskQueueTerminate(queue, true, nullptr, nullptr);

    if (FAILED(hr)) {
        std::fprintf(stderr, "Task queue termination failed\n");
        std::abort();
    }

    XTaskQueueCloseHandle(queue);
    CloseHandle(event);
    XGameRuntimeUninitialize();

    if (result == 0) {
        std::printf("Gaming Runtime: initialized\n");
        std::printf("Task queue: work and completion verified\n");
        std::printf("Host memory: verified from worker thread\n");
        std::printf("Gaming Runtime: uninitialized\n");
    }

    return result;
}
