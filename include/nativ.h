#ifndef NATIV_H
#define NATIV_H

#include <stddef.h>
#include <stdint.h>

typedef struct nativ_host_api {
    size_t page_size;
    int64_t counter_frequency;
    int64_t (__stdcall *counter)(void);
    const void *context;
    uint8_t *(__stdcall *allocate_pages)(const void *, size_t);
    int32_t (__stdcall *release_pages)(const void *, uint8_t *);
} nativ_host_api;

typedef int32_t (__stdcall *nativ_entry_fn)(const nativ_host_api *);

#endif
