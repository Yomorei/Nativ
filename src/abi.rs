#[repr(C)]
pub struct HostApi {
    pub page_size: usize,
    pub counter_frequency: i64,
    pub counter: extern "system" fn() -> i64,
    pub context: *const std::ffi::c_void,
    pub allocate_pages: unsafe extern "system" fn(*const std::ffi::c_void, usize) -> *mut u8,
    pub release_pages: unsafe extern "system" fn(*const std::ffi::c_void, *mut u8) -> i32,
}
