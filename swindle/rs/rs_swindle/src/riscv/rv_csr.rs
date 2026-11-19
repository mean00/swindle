/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2023 1BitSquared <info@1bitsquared.com>
 * Written by Rachel Mant <git@dragonmux.network>
 * All rights reserved.
 *
 * Rust port of the CSR, `dcsr` and `misa` definitions of
 * `blackmagic/src/target/riscv32.c`, made for the Swindle firmware. This file is derived
 * from that C source and stays under the same license as the original Black Magic code
 * reproduced below.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions are met:
 *
 * 1. Redistributions of source code must retain the above copyright notice, this
 *    list of conditions and the following disclaimer.
 *
 * 2. Redistributions in binary form must reproduce the above copyright notice,
 *    this list of conditions and the following disclaimer in the documentation
 *    and/or other materials provided with the distribution.
 *
 * 3. Neither the name of the copyright holder nor the names of its
 *    contributors may be used to endorse or promote products derived from
 *    this software without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 * DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
 * FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 * DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
 * SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 * CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
 * OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
 * OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */

//! RISC-V register numbering: CSR addresses, debug CSR (`dcsr`) bits, `misa`
//! extension bits, abstract register-file bases and the GDB register map.
//!
//! These are pure spec constants shared by `hart.rs` (run control, register
//! access), `stub.rs` (on-target program register use), `commands/mon.rs`
//! (`mon csr <name>`) and the FreeRTOS thread switchers. Nothing here depends
//! on a transport or on the debug module, so any layer may use them.

use crate::target::{RegDesc, RegId, XmlRegKind};

// --- CSR Addresses ---
pub const RV_CSR_FFLAGS: u16 = 0x001;
pub const RV_CSR_FRM: u16 = 0x002;
pub const RV_CSR_FCSR: u16 = 0x003;
pub const RV_CSR_MSTATUS: u16 = 0x300;
pub const RV_CSR_MISA: u16 = 0x301;
pub const RV_CSR_MIE: u16 = 0x304;
pub const RV_CSR_MTVEC: u16 = 0x305;
pub const RV_CSR_MSCRATCH: u16 = 0x340;
pub const RV_CSR_MEPC: u16 = 0x341;
pub const RV_CSR_MCAUSE: u16 = 0x342;
pub const RV_CSR_MTVAL: u16 = 0x343;
pub const RV_CSR_MIP: u16 = 0x344;
pub const RV_CSR_TSELECT: u16 = 0x7a0;
pub const RV_CSR_TDATA1: u16 = 0x7a1;
pub const RV_CSR_TDATA2: u16 = 0x7a2;
pub const RV_CSR_TDATA3: u16 = 0x7a3;
pub const RV_CSR_TINFO: u16 = 0x7a4;
pub const RV_CSR_DCSR: u16 = 0x7b0;
pub const RV_CSR_DPC: u16 = 0x7b1;
pub const RV_CSR_DSCRATCH0: u16 = 0x7b2;
pub const RV_CSR_DSCRATCH1: u16 = 0x7b3;
pub const RV_CSR_MVENDORID: u16 = 0xf11;
pub const RV_CSR_MARCHID: u16 = 0xf12;
pub const RV_CSR_MIMPID: u16 = 0xf13;
pub const RV_CSR_MHARTID: u16 = 0xf14;

// --- Register bases in abstract register space ---
pub const RV_REG_GPR_BASE: u16 = 0x1000;
pub const RV_REG_FPR_BASE: u16 = 0x1020;

// --- GPR numbers (abstract register space, RV32E/I ABI) ---
pub const RV_REG_SP: u8 = 2;
pub const RV_REG_A0: u8 = 10;
pub const RV_REG_A1: u8 = 11;
pub const RV_REG_A2: u8 = 12;
pub const RV_REG_A3: u8 = 13;

// --- dcsr bits ---
pub const RV_DCSR_STEP: u32 = 1 << 2;
pub const RV_DCSR_CAUSE_SHIFT: u32 = 6;
pub const RV_DCSR_CAUSE_MASK: u32 = 0x7 << 6;
pub const RV_DCSR_EBREAKM: u32 = 1 << 15;

// --- misa extension bits ---
pub const RV_MISA_EXT_E: u32 = 1 << 4;
pub const RV_MISA_EXT_F: u32 = 1 << 5;
pub const RV_MISA_EXT_I: u32 = 1 << 8;

// --- GDB register numbering ---
/// GDB numbers CSR `n` as `RV_CSR_GDB_OFFSET + n`, which puts the CSR block
/// above the GPR (0..32) and FPU (33..68) registers. Requested CSRs start at
/// 128 (= `+ mstatus`, 0x300), so GDB numbers 69..127 stay unused.
pub const RV_CSR_GDB_OFFSET: u32 = 128;
/// GDB number of `f0` (single-precision FPU register file).
pub const RV_FPU_GDB_OFFSET: u32 = 33;
/// GDB number of `fflags` (FPU CSRs follow `frm`, `fcsr`).
pub const RV_FPU_GDB_CSR_OFFSET: u32 = 66;

// --- Single-source-of-truth register descriptor slices ---

/// RISC-V architecture-specific register identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiscvRegId {
    /// Control and Status Register (`0x000..=0xfff`).
    Csr(u16),
}

impl From<RiscvRegId> for RegId {
    fn from(reg: RiscvRegId) -> Self {
        RegId::Riscv(reg)
    }
}

const fn rv_gpr(n: u8, id: RegId, name: &'static str, xml_kind: XmlRegKind) -> RegDesc {
    RegDesc {
        id,
        gdb_regnum: n as u32,
        hw_selector: RV_REG_GPR_BASE + n as u16,
        xml_name: name,
        xml_kind,
        in_g_packet: true,
    }
}

/// RISC-V GPRs `x0..x31`; sliced to `16` for RV32E or `32` for RV32I.
pub const RISCV_GPRS: [RegDesc; 32] = [
    rv_gpr(0, RegId::Gpr(0), "zero", XmlRegKind::Bits32ExplicitRegnum),
    rv_gpr(1, RegId::RetAddr, "ra", XmlRegKind::CodePtr),
    rv_gpr(2, RegId::Sp, "sp", XmlRegKind::DataPtr),
    rv_gpr(3, RegId::Gpr(3), "gp", XmlRegKind::DataPtr),
    rv_gpr(4, RegId::Gpr(4), "tp", XmlRegKind::DataPtr),
    rv_gpr(5, RegId::Gpr(5), "t0", XmlRegKind::Bits32),
    rv_gpr(6, RegId::Gpr(6), "t1", XmlRegKind::Bits32),
    rv_gpr(7, RegId::Gpr(7), "t2", XmlRegKind::Bits32),
    rv_gpr(8, RegId::Gpr(8), "fp", XmlRegKind::DataPtr),
    rv_gpr(9, RegId::Gpr(9), "s1", XmlRegKind::Bits32),
    rv_gpr(10, RegId::Gpr(10), "a0", XmlRegKind::Bits32),
    rv_gpr(11, RegId::Gpr(11), "a1", XmlRegKind::Bits32),
    rv_gpr(12, RegId::Gpr(12), "a2", XmlRegKind::Bits32),
    rv_gpr(13, RegId::Gpr(13), "a3", XmlRegKind::Bits32),
    rv_gpr(14, RegId::Gpr(14), "a4", XmlRegKind::Bits32),
    rv_gpr(15, RegId::Gpr(15), "a5", XmlRegKind::Bits32),
    rv_gpr(16, RegId::Gpr(16), "a6", XmlRegKind::Bits32),
    rv_gpr(17, RegId::Gpr(17), "a7", XmlRegKind::Bits32),
    rv_gpr(18, RegId::Gpr(18), "s2", XmlRegKind::Bits32),
    rv_gpr(19, RegId::Gpr(19), "s3", XmlRegKind::Bits32),
    rv_gpr(20, RegId::Gpr(20), "s4", XmlRegKind::Bits32),
    rv_gpr(21, RegId::Gpr(21), "s5", XmlRegKind::Bits32),
    rv_gpr(22, RegId::Gpr(22), "s6", XmlRegKind::Bits32),
    rv_gpr(23, RegId::Gpr(23), "s7", XmlRegKind::Bits32),
    rv_gpr(24, RegId::Gpr(24), "s8", XmlRegKind::Bits32),
    rv_gpr(25, RegId::Gpr(25), "s9", XmlRegKind::Bits32),
    rv_gpr(26, RegId::Gpr(26), "s10", XmlRegKind::Bits32),
    rv_gpr(27, RegId::Gpr(27), "s11", XmlRegKind::Bits32),
    rv_gpr(28, RegId::Gpr(28), "t3", XmlRegKind::Bits32),
    rv_gpr(29, RegId::Gpr(29), "t4", XmlRegKind::Bits32),
    rv_gpr(30, RegId::Gpr(30), "t5", XmlRegKind::Bits32),
    rv_gpr(31, RegId::Gpr(31), "t6", XmlRegKind::Bits32),
];

/// RISC-V `pc` (`dpc` CSR `0x7b1`). `gdb_regnum` is `0` here and equals `isa.gpr_count()` at runtime.
pub const RISCV_PC_DESC: RegDesc = RegDesc {
    id: RegId::Pc,
    gdb_regnum: 0,
    hw_selector: RV_CSR_DPC,
    xml_name: "pc",
    xml_kind: XmlRegKind::CodePtr,
    in_g_packet: true,
};

const fn rv_fpr(fpr_idx: u8, name: &'static str) -> RegDesc {
    RegDesc {
        id: RegId::Fpr(fpr_idx),
        gdb_regnum: RV_FPU_GDB_OFFSET + fpr_idx as u32,
        hw_selector: RV_REG_FPR_BASE + fpr_idx as u16,
        xml_name: name,
        xml_kind: XmlRegKind::RiscvFpuSingle,
        in_g_packet: false,
    }
}

const fn rv_fpu_csr(csr: u16, gdb_regnum: u32, name: &'static str) -> RegDesc {
    RegDesc {
        id: RegId::Riscv(RiscvRegId::Csr(csr)),
        gdb_regnum,
        hw_selector: csr,
        xml_name: name,
        xml_kind: XmlRegKind::RiscvFpuCsr,
        in_g_packet: false,
    }
}

/// RISC-V single-precision FPU feature (`org.gnu.gdb.riscv.fpu`): `f0..f31` + `fflags`, `frm`, `fcsr`.
pub const RISCV_FPU_REGS: [RegDesc; 35] = [
    rv_fpr(0, "ft0"),
    rv_fpr(1, "ft1"),
    rv_fpr(2, "ft2"),
    rv_fpr(3, "ft3"),
    rv_fpr(4, "ft4"),
    rv_fpr(5, "ft5"),
    rv_fpr(6, "ft6"),
    rv_fpr(7, "ft7"),
    rv_fpr(8, "fs0"),
    rv_fpr(9, "fs1"),
    rv_fpr(10, "fa0"),
    rv_fpr(11, "fa1"),
    rv_fpr(12, "fa2"),
    rv_fpr(13, "fa3"),
    rv_fpr(14, "fa4"),
    rv_fpr(15, "fa5"),
    rv_fpr(16, "fa6"),
    rv_fpr(17, "fa7"),
    rv_fpr(18, "fs2"),
    rv_fpr(19, "fs3"),
    rv_fpr(20, "fs4"),
    rv_fpr(21, "fs5"),
    rv_fpr(22, "fs6"),
    rv_fpr(23, "fs7"),
    rv_fpr(24, "fs8"),
    rv_fpr(25, "fs9"),
    rv_fpr(26, "fs10"),
    rv_fpr(27, "fs11"),
    rv_fpr(28, "ft8"),
    rv_fpr(29, "ft9"),
    rv_fpr(30, "ft10"),
    rv_fpr(31, "ft11"),
    rv_fpu_csr(RV_CSR_FFLAGS, RV_FPU_GDB_CSR_OFFSET, "fflags"),
    rv_fpu_csr(RV_CSR_FRM, RV_FPU_GDB_CSR_OFFSET + 1, "frm"),
    rv_fpu_csr(RV_CSR_FCSR, RV_FPU_GDB_CSR_OFFSET + 2, "fcsr"),
];

const fn rv_csr(csr: u16, name: &'static str) -> RegDesc {
    RegDesc {
        id: RegId::Riscv(RiscvRegId::Csr(csr)),
        gdb_regnum: RV_CSR_GDB_OFFSET + csr as u32,
        hw_selector: csr,
        xml_name: name,
        xml_kind: XmlRegKind::RiscvCsr,
        in_g_packet: false,
    }
}

/// CSRs exposed to GDB in `org.gnu.gdb.riscv.csr`.
pub const RISCV_CSR_REGS: [RegDesc; 9] = [
    rv_csr(RV_CSR_MSTATUS, "mstatus"),
    rv_csr(RV_CSR_MISA, "misa"),
    rv_csr(RV_CSR_MIE, "mie"),
    rv_csr(RV_CSR_MTVEC, "mtvec"),
    rv_csr(RV_CSR_MSCRATCH, "mscratch"),
    rv_csr(RV_CSR_MEPC, "mepc"),
    rv_csr(RV_CSR_MCAUSE, "mcause"),
    rv_csr(RV_CSR_MTVAL, "mtval"),
    rv_csr(RV_CSR_MIP, "mip"),
];
