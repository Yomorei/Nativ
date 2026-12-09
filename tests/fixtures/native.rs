#[unsafe(no_mangle)]
pub extern "system" fn nativ_transform(
    value: u64,
    callback: extern "system" fn(u64) -> u64,
) -> u64 {
    callback(value).wrapping_mul(2)
}

#[path = "../../src/abi.rs"]
mod abi;

use abi::HostApi;

#[unsafe(no_mangle)]
pub unsafe extern "system" fn nativ_entry(host: *const HostApi) -> i32 {
    let Some(host) = (unsafe { host.as_ref() }) else {
        return 1;
    };

    if !host.page_size.is_power_of_two() {
        return 2;
    }

    if host.counter_frequency <= 0 {
        return 3;
    }

    let start = (host.counter)();

    std::thread::sleep(std::time::Duration::from_millis(1));

    let end = (host.counter)();

    if start < 0 || end <= start {
        return 4;
    }

    check_memory(host)
}


fn check_memory(host: &HostApi) -> i32 {
    let context = host.context;
    let size = host.page_size + 17;

    unsafe {
        if !(host.allocate_pages)(context, 0).is_null()
            || !(host.allocate_pages)(context, usize::MAX).is_null()
        {
            return 5;
        }

        let first = (host.allocate_pages)(context, size);
        let second = (host.allocate_pages)(context, size);

        if first.is_null() || second.is_null() || first == second {
            return 6;
        }

        if !first.addr().is_multiple_of(host.page_size)
            || !second.addr().is_multiple_of(host.page_size)
        {
            return 7;
        }

        let bytes = std::slice::from_raw_parts_mut(first, size);

        if bytes.iter().any(|&byte| byte != 0) {
            return 8;
        }

        bytes.fill(0xAB);

        let adjacent = std::slice::from_raw_parts(second, size);

        if adjacent.iter().any(|&byte| byte != 0) {
            return 9;
        }

        if (host.release_pages)(context, first.add(1)) != -1
            || (host.release_pages)(context, std::ptr::null_mut()) != -1
        {
            return 10;
        }

        if (host.release_pages)(context, first) != 0 {
            return 11;
        }

        if (host.release_pages)(context, first) != -1 {
            return 12;
        }

        if (host.release_pages)(context, second) != 0 {
            return 13;
        }

        let outstanding = (host.allocate_pages)(context, size);

        if outstanding.is_null() {
            return 14;
        }
    }

    0
}