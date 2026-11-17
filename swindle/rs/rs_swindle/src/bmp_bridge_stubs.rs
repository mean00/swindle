//! Platform glue stubs for Black Magic Debug (`swindle/src/bridge.cpp` replacement).
//!
//! Replaces `swindle/src/bridge.cpp` in `LN_ENABLE_RUST` native builds.

#[repr(C)]
pub struct PlatformTimeout {
    pub time: u32,
}

unsafe extern "C" {
    #[link_name = "\u{1}_Z18bmp_gpio_init_oncev"]
    fn bmp_gpio_init_once();
}

#[unsafe(no_mangle)]
pub extern "C" fn pins_init() {
    unsafe { bmp_gpio_init_once() };
}

#[unsafe(no_mangle)]
pub extern "C" fn platform_init() {}

#[unsafe(no_mangle)]
pub extern "C" fn platform_delay(ms: u32) {
    rust_esprit::delay_ms(ms);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn platform_timeout_set(t: *mut PlatformTimeout, ms: u32) {
    unsafe {
        (*t).time = rust_esprit::time_ms().wrapping_add(ms);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn platform_timeout_is_expired(t: *const PlatformTimeout) -> bool {
    let now = rust_esprit::time_ms();
    let target = unsafe { (*t).time };
    (now.wrapping_sub(target) as i32) >= 0
}
