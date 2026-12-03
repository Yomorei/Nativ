#[unsafe(no_mangle)]
pub extern "system" fn nativ_transform(
    value: u64,
    callback: extern "system" fn(u64) -> u64,
) -> u64 {
    callback(value).wrapping_mul(2)
}
