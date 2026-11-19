//! The Blackmagic-app half of the SDI seam: the tap runs on the probe, so the
//! scan is orchestrated here in Rust, over the class-I SDI RPC.
//!
//! Selected by `../riscv_extra_sdi.rs` on a hosted build only (`crate::hosted`
//! is compiled for those alone, so nothing here needs a `cfg`). The DM-access
//! leaf functions live in `hosted/rpc_host/remote_rpc.rs`
//! (`remote_sdi_reset_rs` / `remote_sdi_dm_read_rs` / `remote_sdi_dm_write_rs`),
//! and the attach itself — the target list, `riscv_dmi_init()` and the hart
//! discovery — is `hosted/dmi_scan.rs::attach_dmi()`, the same one the RVSWD leg
//! uses.

/// Perform a WCH CH32V0xx single-wire debug (SDI) scan.
///
/// The target list lives in this process and the tap runs on the probe, so the
/// scan is orchestrated here over the class-I SDI RPC leaves — the same split
/// the RVSWD leg makes in `crate::hosted::dmi_scan`, which also provides the
/// attach itself (`attach_dmi()`): clear the target list, gate on DMSTATUS, then
/// hand `riscv_dmi_init()` an SDI-backed transport (designer = WCH) so the
/// RISC-V driver discovers the hart and runs the CH32V0xx probe, exactly like
/// the native `sdi_scan()`.
#[unsafe(no_mangle)]
pub extern "C" fn sdi_scan() -> bool {
    if let Some(volt_str) = crate::platform::voltage::target_voltage_str() {
        crate::gdb_println!("Target voltage: ", volt_str);
    }
    // Enter SDI debug mode on the probe: NRST pulse and the unlock sequence.
    // The native tap ignores the reset result and gates on DMSTATUS instead —
    // keep that, so a reset that reports nothing still lets the status read
    // decide.
    let _ = crate::hosted::rpc_host::remote_rpc::remote_sdi_reset_rs();

    let mut status: u32 = 0;
    if !crate::hosted::rpc_host::remote_rpc::remote_sdi_dm_read_rs(SDI_DMSTATUS, &mut status) {
        bmpwarning!("SDI : DMSTATUS read failed, no device answering\n");
        return false;
    }
    if status == SDI_BUS_IDLE_HIGH {
        bmpwarning!("SDI : no target (DMSTATUS=0x{:x}, bus idle high)\n", status);
        return false;
    }

    unsafe {
        crate::hosted::dmi_scan::attach_dmi(
            crate::arch::riscv::dmi::DmiLeg::Sdi,
            sdi_dmi_read,
            sdi_dmi_write,
        )
    }
}

/// CH32V0xx debug-module status register.
const SDI_DMSTATUS: u32 = crate::arch::riscv::dm_regs::RV_DM_STATUS as u32;
/// What an SDI read returns with nothing driving the wire.
const SDI_BUS_IDLE_HIGH: u32 = u32::MAX;
/// Bounded retry budget for one DMI access. An SDI transfer carries no per-access
/// status word, so this only covers a transport that is momentarily busy (right
/// after the unlock, or while the tap re-locks).
const SDI_DMI_MAX_ATTEMPTS: u32 = 4;

/// `riscv_dmi_s.read` over the SDI RPC leg.
unsafe extern "C" fn sdi_dmi_read(
    dmi: *mut crate::arch::riscv::dmi::RiscvDmiC,
    address: u32,
    value: *mut u32,
) -> bool {
    use crate::hosted::dmi_scan::{RV_DMI_FAILURE, RV_DMI_SUCCESS};

    if dmi.is_null() || value.is_null() {
        return false;
    }
    for _ in 0..SDI_DMI_MAX_ATTEMPTS {
        if crate::hosted::rpc_host::remote_rpc::remote_sdi_dm_read_rs(address, unsafe {
            &mut *value
        }) {
            unsafe {
                (*dmi).fault = RV_DMI_SUCCESS;
            }
            return true;
        }
    }
    unsafe {
        (*dmi).fault = RV_DMI_FAILURE;
    }
    false
}

/// `riscv_dmi_s.write` over the SDI RPC leg.
unsafe extern "C" fn sdi_dmi_write(
    dmi: *mut crate::arch::riscv::dmi::RiscvDmiC,
    address: u32,
    value: u32,
) -> bool {
    use crate::hosted::dmi_scan::{RV_DMI_FAILURE, RV_DMI_SUCCESS};

    if dmi.is_null() {
        return false;
    }
    for _ in 0..SDI_DMI_MAX_ATTEMPTS {
        if crate::hosted::rpc_host::remote_rpc::remote_sdi_dm_write_rs(address, value) {
            unsafe {
                (*dmi).fault = RV_DMI_SUCCESS;
            }
            return true;
        }
    }
    unsafe {
        (*dmi).fault = RV_DMI_FAILURE;
    }
    false
}

/// Override the SDI wire timing ('mon sdi_wire'), in ns.
///
/// `0` leaves that number as the SDI tap's own default: the cell, the LOW that
/// carries a 1, the LOW that carries a 0 and the sample point. `no_trim` leaves
/// the counts the model built instead of trimming them onto the cell. The tap
/// re-calibrates on its next mode entry, so `mon sdi_scan` applies a new set.
///
/// The tap these numbers tune runs on the probe, so they are forwarded over the
/// class-I SDI RPC (`SDI.SET_WIRE` -> `rpc_sdi_impl::set_wire` ->
/// `bmp_set_sdi_wire_c` on the probe) instead of being written into this PC's
/// memory, where nothing would read them. A failed leg means the wire was left
/// as it was - no probe answering, or probe firmware from before this command
/// existed - so say so rather than let the echo above imply otherwise.
pub fn bmp_set_sdi_wire(tbit_ns: u32, low1_ns: u32, low0_ns: u32, sample_ns: u32, no_trim: bool) {
    if !crate::hosted::rpc_host::remote_rpc::remote_sdi_set_wire_rs(
        tbit_ns, low1_ns, low0_ns, sample_ns, no_trim,
    ) {
        bmpwarning!(
            "SDI wire : the probe did not take the timing (no answer, or no SDI support)\n"
        );
    }
}
// EOF
