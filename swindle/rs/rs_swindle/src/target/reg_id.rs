//! Architecture-neutral register identifiers and single-source-of-truth descriptors.
//!
//! `RegId` decouples internal callers (stubs, FreeRTOS thread switchers, fault
//! unwinders) from GDB wire register numbers (`RegId::Gdb`) and physical hardware
//! selectors (Cortex-M `DCRSR` / RISC-V DMI `regno`).

use crate::arch::arm::ArmRegId;
use crate::arch::riscv::RiscvRegId;

/// Architecture-neutral register identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegId {
    /// Program counter (`r15` on ARM, `dpc` on RISC-V).
    Pc,
    /// Stack pointer (`r13` on ARM, `x2` on RISC-V).
    Sp,
    /// Link / return address (`r14`/`lr` on ARM, `x1`/`ra` on RISC-V).
    RetAddr,
    /// ABI argument / return register (`r0..r3` on ARM, `a0..a3` on RISC-V).
    Arg(u8),
    /// Core status register (`xpsr` on ARM, `mstatus` on RISC-V).
    Status,

    /// General-purpose register `0..N` (bounds-checked per ISA).
    Gpr(u8),
    /// Floating-point register (returns `TargetError::Unsupported` if no FPU).
    Fpr(u8),

    /// ARM Cortex-M architecture-specific register.
    Arm(ArmRegId),
    /// RISC-V architecture-specific register.
    Riscv(RiscvRegId),

    /// GDB wire register number; used solely at the `p`/`P` packet boundary.
    Gdb(u32),
}

/// XML attribute template for a register entry in `target.xml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlRegKind {
    /// `<reg name="..." bitsize="32"/>`
    Bits32,
    /// `<reg name="..." bitsize="32" type="data_ptr"/>`
    DataPtr,
    /// `<reg name="..." bitsize="32" type="code_ptr"/>`
    CodePtr,
    /// `<reg name="..." bitsize="32" save-restore="no"/>`
    SaveRestoreNo,
    /// `<reg name="..." bitsize="32" save-restore="no" type="data_ptr"/>`
    SaveRestoreNoDataPtr,
    /// `<reg name="..." bitsize="32" regnum="N"/>`
    Bits32ExplicitRegnum,
    /// `<reg name="..." bitsize="32" type="ieee_single" regnum="N" group="float"/>`
    RiscvFpuSingle,
    /// `<reg name="..." bitsize="32" type="int" regnum="N" group="float" save-restore="no"/>`
    RiscvFpuCsr,
    /// `<reg name="..." bitsize="32" regnum="N"  save-restore="no"/>`
    RiscvCsr,
    /// Included in `g`/`G` and `p`/`P` wire numbering, omitted from XML (e.g. `s0..s31` when XML emits `d0..d15`).
    OmitFromXml,
}

/// Single-source-of-truth register descriptor shared by XML emission, `reg_read`/`reg_write`, and `regs_read`/`regs_write`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegDesc {
    pub id: RegId,
    pub gdb_regnum: u32,
    pub hw_selector: u16,
    pub xml_name: &'static str,
    pub xml_kind: XmlRegKind,
    pub in_g_packet: bool,
}

/// Look up `id` in `slice`, shifting `desc.gdb_regnum` by `gdb_offset` when matching `RegId::Gdb`.
pub fn resolve_in_slice(slice: &[RegDesc], id: RegId, gdb_offset: u32) -> Option<u16> {
    match id {
        RegId::Gdb(reg) => slice
            .iter()
            .find(|d| d.gdb_regnum + gdb_offset == reg)
            .map(|d| d.hw_selector),
        _ => slice.iter().find(|d| d.id == id).map(|d| d.hw_selector),
    }
}
