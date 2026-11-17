//! The firmware half of the SDI seam: the probe's own SDI transport, and the DM
//! wrappers over it.
//!
//! Selected by `../riscv_extra_sdi.rs` on every build that is not hosted. The
//! hosted build does not use this file at all: there the tap runs on the probe
//! and the scan is orchestrated over the class-I SDI RPC
//! (`riscv_extra_sdi_hosted.rs`).

/// The SDI part of the C FFI — the generic bindings are in `rn_bmp_cmd_c.rs`.
///
/// Declared next to the code that uses them, so that no SDI name is left in a
/// generic file. On a native build these are the SDI transport (`sdi_template.h`
/// plus the platform tap) and the `mon sdi_wire` knob setter
/// (`bmp_riscv_extra_sdi_c.cpp`); with `SWINDLE_WITH_SDI=OFF` the same symbols
/// come from the stubs (`bmp_riscv_extra_stubs.cpp` /
/// `bmp_riscv_extra_sdi_stubs_c.cpp`), so these declarations stay valid.
mod c {
    unsafe extern "C" {
        pub fn bmp_set_sdi_wire_c(
            tbit_ns: u32,
            low1_ns: u32,
            low0_ns: u32,
            sample_ns: u32,
            no_trim: bool,
        );
        pub fn sdi_scan() -> bool;
        pub fn bmp_sdi_dm_reset_c() -> bool;
        pub fn bmp_sdi_dm_read_status_c(adr: u8, value: *mut u32) -> u8;
        pub fn bmp_sdi_dm_write_status_c(adr: u8, value: u32) -> u8;
    }
}

/// Perform a WCH CH32V0xx single-wire debug (SDI) scan.
///
/// The firmware runs the SDI probe directly (`sdi_scan` in the tap); the voltage
/// line is printed here, in front of it, so both halves report the same way.
pub fn sdi_scan() -> bool {
    if let Some(volt_str) = crate::platform::voltage::target_voltage_str() {
        crate::gdb_println!("Target voltage: ", volt_str);
    }
    unsafe { c::sdi_scan() }
}

/// Override the SDI wire timing ('mon sdi_wire'), in ns.
///
/// `0` leaves that number as the SDI tap's own default: the cell, the LOW that
/// carries a 1, the LOW that carries a 0 and the sample point. `no_trim` leaves
/// the counts the model built instead of trimming them onto the cell. The SDI tap
/// re-calibrates on its next mode entry, so `mon sdi_scan` applies a new set.
pub fn bmp_set_sdi_wire(tbit_ns: u32, low1_ns: u32, low0_ns: u32, sample_ns: u32, no_trim: bool) {
    unsafe { c::bmp_set_sdi_wire_c(tbit_ns, low1_ns, low0_ns, sample_ns, no_trim) }
}

/// Enter SDI debug mode: reset the SDI debug module (upload the transport on
/// RP2040, NRST pulse and the 0x7e/0x7d unlock on the LN bit-bang).
pub fn sdi_dm_start() {
    unsafe {
        c::bmp_sdi_dm_reset_c();
    }
}

/// Read one SDI debug-module register returning an explicit [`WireResult<u32>`].
pub fn try_sdi_read(adr: u8) -> crate::platform::wire_error::WireResult<u32> {
    let mut ret: u32 = 0;
    let status = unsafe { c::bmp_sdi_dm_read_status_c(adr, &mut ret) };
    crate::platform::wire_error::WireError::into_read_result(status, ret)
}

/// Write one SDI debug-module register returning an explicit [`WireResult<()>`].
pub fn try_sdi_write(adr: u8, data: u32) -> crate::platform::wire_error::WireResult<()> {
    let status = unsafe { c::bmp_sdi_dm_write_status_c(adr, data) };
    crate::platform::wire_error::WireError::check(status)
}

/// Read one SDI debug-module register. Returns `(ok, value)`.
pub fn bmp_sdi_read(adr: u8) -> (bool, u32) {
    match try_sdi_read(adr) {
        Ok(val) => (true, val),
        Err(_) => (false, 0xFFFF_FFFF),
    }
}

/// Write one SDI debug-module register.
pub fn bmp_sdi_write(adr: u8, data: u32) -> bool {
    try_sdi_write(adr, data).is_ok()
}
// EOF
