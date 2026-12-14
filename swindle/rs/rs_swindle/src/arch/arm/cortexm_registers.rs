/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2015 Gareth McMullin <gareth@blacksphere.co.nz>
 *
 * Rust port of the register map of `blackmagic/src/target/cortexm.h`, made for the Swindle
 * firmware. This file is derived from that C source and stays under the same license as
 * the original Black Magic code reproduced below.
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

//! Cortex-M register map: the `CORTEXM_*` addresses, bit fields and register-file sizes
//! that `super::cortexm` works from.
//!
//! These are the constants of `blackmagic/src/target/cortexm.h`: the System Control Space
//! window and its registers, the FPB and DWT unit bases, the field masks of every register
//! the layer touches, and the sizes of the register-file image. Nothing here does any work;
//! `cortexm.rs` pulls the whole set in with a glob import so the code below reads like the
//! C did.
//!
//! The C names that do not start with `CORTEXM_` live here too, because they describe the
//! same thing and are used from the same place: the CTR fields, the comparator counts, the
//! banked debug-register indices, the CPUID masks and core part numbers of `cortex.h`, and
//! the register-file transfer tables.

use crate::target::{RegDesc, RegId, XmlRegKind};

/* --- system control space and its registers --- */
pub(crate) const CORTEXM_SCS_BASE: u32 = 0xe000_e000;
pub(crate) const CORTEXM_ICSR: u32 = CORTEXM_SCS_BASE + 0xd04;
pub(crate) const CORTEXM_AIRCR: u32 = CORTEXM_SCS_BASE + 0xd0c;
pub(crate) const CORTEXM_CCR: u32 = CORTEXM_SCS_BASE + 0xd14;
pub(crate) const CORTEXM_CFSR: u32 = CORTEXM_SCS_BASE + 0xd28;
pub(crate) const CORTEXM_HFSR: u32 = CORTEXM_SCS_BASE + 0xd2c;
pub(crate) const CORTEXM_DFSR: u32 = CORTEXM_SCS_BASE + 0xd30;
/// Fault address of the last precise data bus fault (`CFSR.BFSR.BFARVALID`).
pub(crate) const CORTEXM_BFAR: u32 = CORTEXM_SCS_BASE + 0xd38;
/// Fault address of the last memory-management fault (`CFSR.MMFSR.MMARVALID`).
pub(crate) const CORTEXM_MMFAR: u32 = CORTEXM_SCS_BASE + 0xd34;
pub(crate) const CORTEXM_ID_PFR1: u32 = CORTEXM_SCS_BASE + 0xd44;
pub(crate) const CORTEXM_CTR: u32 = CORTEXM_SCS_BASE + 0xd7c;
pub(crate) const CORTEXM_CPACR: u32 = CORTEXM_SCS_BASE + 0xd88;
pub(crate) const CORTEXM_DHCSR: u32 = CORTEXM_SCS_BASE + 0xdf0;
#[allow(dead_code)]
pub(crate) const CORTEXM_DCRSR: u32 = CORTEXM_SCS_BASE + 0xdf4;
#[allow(dead_code)]
pub(crate) const CORTEXM_DCRDR: u32 = CORTEXM_SCS_BASE + 0xdf8;
pub(crate) const CORTEXM_DEMCR: u32 = CORTEXM_SCS_BASE + 0xdfc;
/// Debug Security Control and Status Register (ARMv8-M, Security extension only): which
/// domain the processor is in and which banked debug registers are visible.
pub(crate) const CORTEXM_DSCSR: u32 = CORTEXM_SCS_BASE + 0xe08;

/* cache maintenance */
pub(crate) const CORTEXM_ICIALLU: u32 = CORTEXM_SCS_BASE + 0xf50;
pub(crate) const CORTEXM_DCCMVAC: u32 = CORTEXM_SCS_BASE + 0xf68;
pub(crate) const CORTEXM_DCCIMVAC: u32 = CORTEXM_SCS_BASE + 0xf70;

/* Flash Patch and Breakpoint unit */
pub(crate) const CORTEXM_FPB_BASE: u32 = 0xe000_2000;
pub(crate) const CORTEXM_FPB_CTRL: u32 = CORTEXM_FPB_BASE;
pub(crate) const CORTEXM_FPB_COMP_OFFSET: u32 = 0x008;
pub(crate) const CORTEXM_FPB_COMP_STRIDE: u32 = 4;

/* Data Watchpoint and Trace unit */
pub(crate) const CORTEXM_DWT_BASE: u32 = 0xe000_1000;
pub(crate) const CORTEXM_DWT_CTRL: u32 = CORTEXM_DWT_BASE;
pub(crate) const CORTEXM_DWT_COMP_OFFSET: u32 = 0x020;
pub(crate) const CORTEXM_DWT_MASK_OFFSET: u32 = 0x024;
pub(crate) const CORTEXM_DWT_FUNC_OFFSET: u32 = 0x028;
pub(crate) const CORTEXM_DWT_SLOT_STRIDE: u32 = 0x10;

/* --- bit fields --- */
pub(crate) const CORTEXM_AIRCR_VECTKEY: u32 = 0x05fa << 16;
pub(crate) const CORTEXM_AIRCR_SYSRESETREQ: u32 = 1 << 2;
pub(crate) const CORTEXM_AIRCR_VECTCLRACTIVE: u32 = 1 << 1;
pub(crate) const CORTEXM_CCR_DCACHE_ENABLE: u32 = 1 << 16;
pub(crate) const CORTEXM_CCR_ICACHE_ENABLE: u32 = 1 << 17;
pub(crate) const CORTEXM_HFSR_FORCED: u32 = 1 << 30;
pub(crate) const CORTEXM_DFSR_RESETALL: u32 = 0x1f;
pub(crate) const CORTEXM_DFSR_VCATCH: u32 = 1 << 3;
pub(crate) const CORTEXM_DFSR_DWTTRAP: u32 = 1 << 2;
pub(crate) const CORTEXM_DFSR_BKPT: u32 = 1 << 1;
pub(crate) const CORTEXM_DFSR_HALTED: u32 = 1;
/// ARMv8-M ID_PFR1 Security Extension (TrustZone) bits [7:4] mask.
/// A non-zero value in this 4-bit field indicates TrustZone security extension is implemented.
pub(crate) const CORTEXM_ID_PFR1_SECEXT_IMPL: u32 = 0x0f << 4;
/// `DSCSR.CDS`: the processor is currently in the Secure state.
///
/// Bit 16 of the register: "Current domain Secure" (ARM CMSIS `DCB_DSCSR_CDS_Pos`, and
/// table 253 of the RP2350 datasheet, which is the M33 half of the same definition).
pub(crate) const CORTEXM_DSCSR_CDS: u32 = 1 << 16;
pub(crate) const CORTEXM_DHCSR_DBGKEY: u32 = 0xa05f_0000;
pub(crate) const CORTEXM_DHCSR_S_RESET_ST: u32 = 1 << 25;
pub(crate) const CORTEXM_DHCSR_S_REGRDY: u32 = 1 << 16;
pub(crate) const CORTEXM_DHCSR_S_HALT: u32 = 1 << 17;
pub(crate) const CORTEXM_DHCSR_C_MASKINTS: u32 = 1 << 3;
pub(crate) const CORTEXM_DHCSR_C_STEP: u32 = 1 << 2;
pub(crate) const CORTEXM_DHCSR_C_HALT: u32 = 1 << 1;
pub(crate) const CORTEXM_DHCSR_C_DEBUGEN: u32 = 1;
pub(crate) const CORTEXM_DCRSR_REG_WRITE: u32 = 1 << 16;
pub(crate) const CORTEXM_DEMCR_TRCENA: u32 = 1 << 24;
pub(crate) const CORTEXM_DEMCR_VC_HARDERR: u32 = 1 << 10;
pub(crate) const CORTEXM_DEMCR_VC_CORERESET: u32 = 1;
pub(crate) const CORTEXM_FPB_CTRL_REV_MASK: u32 = 0xf;
pub(crate) const CORTEXM_FPB_CTRL_REV_SHIFT: u32 = 28;
pub(crate) const CORTEXM_FPB_CTRL_NUM_CODE_H: u32 = 0x7 << 12;
pub(crate) const CORTEXM_FPB_CTRL_NUM_CODE_L: u32 = 0xf << 4;
pub(crate) const CORTEXM_FPB_CTRL_KEY: u32 = 1 << 1;
pub(crate) const CORTEXM_FPB_CTRL_ENABLE: u32 = 1;
pub(crate) const CORTEXM_FPB_COMP_ENABLE: u32 = 1;
pub(crate) const CORTEXM_FPB_V1_ADDR_MASK: u32 = 0x1fff_fffc;
pub(crate) const CORTEXM_FPB_V1_REPLACE_LOWER: u32 = 0x4000_0000;
pub(crate) const CORTEXM_FPB_V1_REPLACE_UPPER: u32 = 0x8000_0000;
pub(crate) const CORTEXM_DWT_MASK_MAX: u32 = 31;
pub(crate) const CORTEXM_DWT_FUNC_MATCHED: u32 = 1 << 24;
pub(crate) const CORTEXM_DWT_FUNC_DATAVSIZE_WORD: u32 = 2 << 10;
pub(crate) const CORTEXM_DWT_FUNC_FUNC_READ: u32 = 5;
pub(crate) const CORTEXM_DWT_FUNC_FUNC_WRITE: u32 = 6;
pub(crate) const CORTEXM_DWT_FUNC_FUNC_ACCESS: u32 = 7;
pub(crate) const CORTEXM_DWTV2_FUNC_MATCH_READ: u32 = 6;
pub(crate) const CORTEXM_DWTV2_FUNC_MATCH_WRITE: u32 = 5;
pub(crate) const CORTEXM_DWTV2_FUNC_MATCH_ACCESS: u32 = 4;
pub(crate) const CORTEXM_DWTV2_FUNC_ACTION_DEBUG_EVENT: u32 = 1 << 4;
pub(crate) const CORTEXM_DWTV2_FUNC_LEN_SHIFT: u32 = 10;
#[allow(dead_code)]
pub(crate) const CORTEXM_XPSR_THUMB: u32 = 1 << 24;

/* --- register file layout --- */

/// Register file size the C layer installs before TrustZone/FPU are accounted for
/// (`CORTEXM_GENERAL_REG_COUNT` 32-bit registers).
pub(crate) const CORTEXM_GENERAL_REG_COUNT: usize = 20;
/// TrustZone adds the secure/non-secure stack pointer, limit and state registers.
pub(crate) const CORTEXM_TRUSTZONE_REG_COUNT: usize = 10;
/// Size of the register file image C walks: 13 GP + 4 SP + 3 SYS + 10 TrustZone + 33 FPU.
pub(crate) const CORTEXM_MAX_REG_COUNT: usize = 13 + 4 + 3 + 10 + 33;

/// `xPSR` is exposed at GDB register 25 but selected as 16.
pub(crate) const CORTEXM_XPSR_NEW_REGNUM: u32 = 25;

/* --- cache type register (CTR) --- */
pub(crate) const CORTEX_CTR_FORMAT_SHIFT: u32 = 29;
pub(crate) const CORTEX_CTR_FORMAT_ARMV7: u32 = 4;
pub(crate) const CORTEX_CTR_ICACHE_LINE_MASK: u32 = 0xf;
pub(crate) const CORTEX_CTR_DCACHE_LINE_SHIFT: u32 = 16;
pub(crate) const CORTEX_CTR_DCACHE_LINE_MASK: u32 = 0xf;

/// FPB code comparators a core may have (C `CORTEX_MAX_BREAKPOINTS`).
pub(crate) const CORTEX_MAX_BREAKPOINTS: u8 = 8;
/// DWT comparators a core may have (C `CORTEX_MAX_WATCHPOINTS`).
pub(crate) const CORTEX_MAX_WATCHPOINTS: u8 = 8;

/// `DB_*` indices of the banked debug registers (C `enum { DB_DHCSR, DB_DCRSR, … }`).
pub(crate) const DB_DHCSR: u32 = 0;
pub(crate) const DB_DCRSR: u32 = 1;
pub(crate) const DB_DCRDR: u32 = 2;

/* --- CPUID: offset in the debug address space, field masks and part numbers --- */

/// Offset of the CPUID register in the core's debug address space (C `CORTEX_CPUID`).
pub(crate) const CORTEX_CPUID: u16 = 0xd00;
/// `CPUID.PARTNO` field mask: the core identification.
pub(crate) const CORTEX_CPUID_PARTNO_MASK: u32 = 0x0000_fff0;
/// `CPUID.REVISION` field mask (`r` of `r<p>`).
pub(crate) const CORTEX_CPUID_REVISION_MASK: u32 = 0x00f0_0000;
/// `CPUID.PATCH` field mask (`p` of `r<p>`).
pub(crate) const CORTEX_CPUID_PATCH_MASK: u32 = 0x0000_000f;

/* Cortex-M CPUIDs (`cortex.h`) */
pub(crate) const CORTEX_M0: u32 = 0xc200;
pub(crate) const CORTEX_M0P: u32 = 0xc600;
pub(crate) const CORTEX_M3: u32 = 0xc230;
pub(crate) const CORTEX_M4: u32 = 0xc240;
pub(crate) const CORTEX_M7: u32 = 0xc270;
pub(crate) const CORTEX_M23: u32 = 0xd200;
pub(crate) const CORTEX_M33: u32 = 0xd210;
pub(crate) const CORTEX_M55: u32 = 0xd220;
pub(crate) const STAR_MC1: u32 = 0x1320;
/* Cortex-R CPUIDs */
pub(crate) const CORTEX_R4: u32 = 0xc140;
pub(crate) const CORTEX_R5: u32 = 0xc150;
/* Cortex-A CPUIDs */
pub(crate) const CORTEX_A5: u32 = 0xc050;
pub(crate) const CORTEX_A7: u32 = 0xc070;
pub(crate) const CORTEX_A8: u32 = 0xc080;
pub(crate) const CORTEX_A9: u32 = 0xc090;
pub(crate) const CORTEX_A55: u32 = 0xd050;

/* --- register file layout as the layer indexes it --- */

/// Register file indices used while unwinding a fault (C `CORTEX_REG_*`).
pub(crate) const CORTEX_REG_SP: usize = 13;
pub(crate) const CORTEX_REG_LR: usize = 14;
pub(crate) const CORTEX_REG_PC: usize = 15;
pub(crate) const CORTEX_REG_MSP: usize = 17;
pub(crate) const CORTEX_REG_PSP: usize = 18;
pub(crate) const CORTEX_REG_SPECIAL: usize = 19;
/// `CONTROL.FPCA` in the packed special register: an extended (FPU) exception frame.
pub(crate) const CORTEX_SPECIAL_FPCA: u32 = 0x0200_0000;
/// `CONTROL.SPSEL`: thread mode was using the process stack pointer.
pub(crate) const CORTEX_SPECIAL_SPSEL: u32 = 0x0400_0000;

/// FPU adds `fpscr` and `s0`-`s31`.
pub(crate) const CORTEX_FLOAT_REG_COUNT: usize = 33;

/* --- single-source-of-truth register descriptor slices --- */

/// ARM Cortex-M architecture-specific register identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmRegId {
    /// Main Stack Pointer (`DCRSR` `0x11`).
    Msp,
    /// Process Stack Pointer (`DCRSR` `0x12`).
    Psp,
    /// Packed `CONTROL`/`FAULTMASK`/`BASEPRI`/`PRIMASK` (`DCRSR` `0x14`).
    Special,
    /// TrustZone non-secure MSP (`DCRSR` `0x18`).
    MspNs,
    /// TrustZone non-secure PSP (`DCRSR` `0x19`).
    PspNs,
    /// TrustZone non-secure MSPLIM (`DCRSR` `0x1e`).
    MsplimNs,
    /// TrustZone non-secure PSPLIM (`DCRSR` `0x1f`).
    PsplimNs,
    /// TrustZone non-secure special/state (`DCRSR` `0x23`).
    StateNs,
    /// TrustZone secure MSP (`DCRSR` `0x1a`).
    MspS,
    /// TrustZone secure PSP (`DCRSR` `0x1b`).
    PspS,
    /// TrustZone secure MSPLIM (`DCRSR` `0x1c`).
    MsplimS,
    /// TrustZone secure PSPLIM (`DCRSR` `0x1d`).
    PsplimS,
    /// TrustZone secure special/state (`DCRSR` `0x22`).
    StateS,
    /// FPU status and control register (`DCRSR` `0x21`).
    Fpscr,
}

impl From<ArmRegId> for RegId {
    fn from(reg: ArmRegId) -> Self {
        RegId::Arm(reg)
    }
}

const fn cortexm_gpr_desc(n: u8, name: &'static str) -> RegDesc {
    RegDesc {
        id: RegId::Gpr(n),
        gdb_regnum: n as u32,
        hw_selector: n as u16,
        xml_name: name,
        xml_kind: XmlRegKind::Bits32,
        in_g_packet: true,
    }
}

/// Core ARM M-profile registers (`org.gnu.gdb.arm.m-profile`): `r0..r12`, `sp`, `lr`, `pc`, `xpsr`.
pub(crate) const CORTEXM_BASE_REGS: [RegDesc; 17] = [
    cortexm_gpr_desc(0, "r0"),
    cortexm_gpr_desc(1, "r1"),
    cortexm_gpr_desc(2, "r2"),
    cortexm_gpr_desc(3, "r3"),
    cortexm_gpr_desc(4, "r4"),
    cortexm_gpr_desc(5, "r5"),
    cortexm_gpr_desc(6, "r6"),
    cortexm_gpr_desc(7, "r7"),
    cortexm_gpr_desc(8, "r8"),
    cortexm_gpr_desc(9, "r9"),
    cortexm_gpr_desc(10, "r10"),
    cortexm_gpr_desc(11, "r11"),
    cortexm_gpr_desc(12, "r12"),
    RegDesc {
        id: RegId::Sp,
        gdb_regnum: 13,
        hw_selector: 13,
        xml_name: "sp",
        xml_kind: XmlRegKind::DataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::RetAddr,
        gdb_regnum: 14,
        hw_selector: 14,
        xml_name: "lr",
        xml_kind: XmlRegKind::CodePtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Pc,
        gdb_regnum: 15,
        hw_selector: 15,
        xml_name: "pc",
        xml_kind: XmlRegKind::CodePtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Status,
        gdb_regnum: CORTEXM_XPSR_NEW_REGNUM,
        hw_selector: 16,
        xml_name: "xpsr",
        xml_kind: XmlRegKind::Bits32ExplicitRegnum,
        in_g_packet: true,
    },
];

/// Cortex-M system registers (`org.gnu.gdb.arm.m-system`): `msp`, `psp`, `state`.
pub(crate) const CORTEXM_SYS_REGS: [RegDesc; 3] = [
    RegDesc {
        id: RegId::Arm(ArmRegId::Msp),
        gdb_regnum: 26,
        hw_selector: 0x11,
        xml_name: "msp",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::Psp),
        gdb_regnum: 27,
        hw_selector: 0x12,
        xml_name: "psp",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::Special),
        gdb_regnum: 28,
        hw_selector: 0x14,
        xml_name: "state",
        xml_kind: XmlRegKind::SaveRestoreNo,
        in_g_packet: true,
    },
];

/// Cortex-M TrustZone registers (`org.gnu.gdb.arm.m-secext`).
pub(crate) const CORTEXM_TRUSTZONE_REGS: [RegDesc; 10] = [
    RegDesc {
        id: RegId::Arm(ArmRegId::MspNs),
        gdb_regnum: 29,
        hw_selector: 0x18,
        xml_name: "msp_ns",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::PspNs),
        gdb_regnum: 30,
        hw_selector: 0x19,
        xml_name: "psp_ns",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::MsplimNs),
        gdb_regnum: 31,
        hw_selector: 0x1e,
        xml_name: "msplim_ns",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::PsplimNs),
        gdb_regnum: 32,
        hw_selector: 0x1f,
        xml_name: "psplim_ns",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::StateNs),
        gdb_regnum: 33,
        hw_selector: 0x23,
        xml_name: "state_ns",
        xml_kind: XmlRegKind::SaveRestoreNo,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::MspS),
        gdb_regnum: 34,
        hw_selector: 0x1a,
        xml_name: "msp_s",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::PspS),
        gdb_regnum: 35,
        hw_selector: 0x1b,
        xml_name: "psp_s",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::MsplimS),
        gdb_regnum: 36,
        hw_selector: 0x1c,
        xml_name: "msplim_s",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::PsplimS),
        gdb_regnum: 37,
        hw_selector: 0x1d,
        xml_name: "psplim_s",
        xml_kind: XmlRegKind::SaveRestoreNoDataPtr,
        in_g_packet: true,
    },
    RegDesc {
        id: RegId::Arm(ArmRegId::StateS),
        gdb_regnum: 38,
        hw_selector: 0x22,
        xml_name: "state_s",
        xml_kind: XmlRegKind::SaveRestoreNo,
        in_g_packet: true,
    },
];

const fn cortexm_fpr_desc(n: u8) -> RegDesc {
    RegDesc {
        id: RegId::Fpr(n),
        gdb_regnum: 1 + n as u32,
        hw_selector: 0x40 + n as u16,
        xml_name: "",
        xml_kind: XmlRegKind::OmitFromXml,
        in_g_packet: true,
    }
}

/// Cortex-M FPU registers (`fpscr` + `s0..s31`). `gdb_regnum` is relative to the FPU block base
/// (`29` without TrustZone, `39` with TrustZone).
pub(crate) const CORTEXM_FPU_REGS: [RegDesc; 33] = [
    RegDesc {
        id: RegId::Arm(ArmRegId::Fpscr),
        gdb_regnum: 0,
        hw_selector: 0x21,
        xml_name: "fpscr",
        xml_kind: XmlRegKind::Bits32,
        in_g_packet: true,
    },
    cortexm_fpr_desc(0),
    cortexm_fpr_desc(1),
    cortexm_fpr_desc(2),
    cortexm_fpr_desc(3),
    cortexm_fpr_desc(4),
    cortexm_fpr_desc(5),
    cortexm_fpr_desc(6),
    cortexm_fpr_desc(7),
    cortexm_fpr_desc(8),
    cortexm_fpr_desc(9),
    cortexm_fpr_desc(10),
    cortexm_fpr_desc(11),
    cortexm_fpr_desc(12),
    cortexm_fpr_desc(13),
    cortexm_fpr_desc(14),
    cortexm_fpr_desc(15),
    cortexm_fpr_desc(16),
    cortexm_fpr_desc(17),
    cortexm_fpr_desc(18),
    cortexm_fpr_desc(19),
    cortexm_fpr_desc(20),
    cortexm_fpr_desc(21),
    cortexm_fpr_desc(22),
    cortexm_fpr_desc(23),
    cortexm_fpr_desc(24),
    cortexm_fpr_desc(25),
    cortexm_fpr_desc(26),
    cortexm_fpr_desc(27),
    cortexm_fpr_desc(28),
    cortexm_fpr_desc(29),
    cortexm_fpr_desc(30),
    cortexm_fpr_desc(31),
];
