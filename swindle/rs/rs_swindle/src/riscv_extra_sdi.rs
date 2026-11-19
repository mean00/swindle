//! WCH CH32V0xx single-wire debug (SDI) — the Rust half of the optional SDI
//! feature: the two `mon` commands, and the pick of the implementation.
//!
//! This module is one side of the seam described in
//! `swindle/include/bmp_riscv_extra.h`: the SDI names the rest of the firmware
//! may use live here and in the two halves below, and no generic file has one.
//! `lib.rs` selects it as `crate::riscv_extra` when the `sdi` cargo feature is on
//! (`SWINDLE_WITH_SDI=ON`, wired in `swindle/rs/CMakeLists.txt`) or when the
//! build is hosted; with the feature off `riscv_extra_sdi_stubs.rs` takes its
//! place, so the option off and these files deleted leaves a plain SWD/RVSWD
//! probe whose `mon sdi_scan` reports the failure it always reports, exactly like
//! the C stubs behind it.
//!
//! Which half reaches the wire is one feature test, because the two share
//! nothing but the API:
//!
//!   * `riscv_extra_sdi_native.rs` — the firmware: the C FFI of the SDI transport
//!     (`sdi_template.h` plus the platform tap) and the DM wrappers over it;
//!   * `riscv_extra_sdi_hosted.rs` — the Blackmagic-app build: the tap runs on
//!     the probe, so the same stage-1 sequence is orchestrated in Rust over the
//!     class-I SDI RPC (leaves in `hosted/rpc_host/remote_rpc.rs`) and attached
//!     through `hosted/dmi_scan.rs`.
//!
//! The two `mon` handlers below are the only callers of the selected half, which
//! is what keeps the two APIs identical: a name one half is missing fails the
//! build here, not on the target.

#[cfg(feature = "hosted")]
#[path = "riscv_extra_sdi_hosted.rs"]
mod hosted;
#[cfg(feature = "hosted")]
pub use hosted::*;

#[cfg(not(feature = "hosted"))]
#[path = "riscv_extra_sdi_native.rs"]
mod native;
#[cfg(not(feature = "hosted"))]
pub use native::*;

// bmplog! is a compile-time toggle: setup_log!(false) makes it a no-op in this
// file (see bmplogger.rs).
setup_log!(false);

use crate::encoder::encoder;
use crate::parsing_util::convert_param_to_integer;

/// Handle `mon sdi_scan` — probe for WCH CH32V0xx SDI devices.
pub fn _sdi_scan(_command: &str, _args: &[&str]) -> bool {
    // A closure, not the bare fn item: the hosted `sdi_scan` is `extern "C"`,
    // and an `extern "C"` fn does not implement `Fn`.
    #[allow(clippy::redundant_closure)]
    let scan = || sdi_scan();
    crate::commands::mon::common_scan("sdi_scan", scan)
}

/**
 * SDI bit-bang wire timing: `mon sdi_wire <tbit> <low1> <low0> <sample> [notrim]`,
 * all in ns, `0` keeping the tap's own default for that number.
 *
 * The four numbers §2.2 builds the transport from: the cell, the LOW that carries
 * a 1, the LOW that carries a 0, and the point a response bit is sampled at. The
 * tap calibrates on its next mode entry, so `mon sdi_wire ...` followed by
 * `mon sdi_scan` measures the new waveform: a sweep of the wire needs neither a
 * rebuild nor a reboot. `notrim` leaves the counts the model built instead of
 * trimming them onto the cell - the LOW/HIGH fractions stay exact, the cell does
 * not - which is what tells the two apart on the wire.
 */
pub fn _sdi_wire(_command: &str, args: &[&str]) -> bool {
    if args.len() < 4 {
        gdb_print!(
            "usage: mon sdi_wire <tbit_ns> <low1_ns> <low0_ns> <sample_ns> [notrim], 0 = tap default\n"
        );
        encoder::reply_ok();
        return true;
    }
    let mut ns = [0u32; 4];
    for (slot, arg) in ns.iter_mut().zip(args.iter()) {
        let (ok, value) = convert_param_to_integer(arg);
        if !ok {
            return false;
        }
        *slot = value;
    }
    let no_trim = args.len() > 4 && args[4] == "notrim";
    bmp_set_sdi_wire(ns[0], ns[1], ns[2], ns[3], no_trim);
    gdb_println!(
        "SDI wire : tbit=",
        ns[0],
        " low1=",
        ns[1],
        " low0=",
        ns[2],
        " sample=",
        ns[3],
        " (0 = the tap's default)"
    );
    if no_trim {
        gdb_print!("SDI wire : notrim (counts are the model's, untrimmed)\n");
    }
    gdb_print!("run 'mon sdi_scan' to calibrate against it\n");
    encoder::reply_ok();
    true
}
// EOF
