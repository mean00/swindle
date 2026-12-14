/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2012-2020  Black Sphere Technologies Ltd.
 * Written by Gareth McMullin <gareth@blacksphere.co.nz>,
 * Copyright (C) 2022-2023 1BitSquared <info@1bitsquared.com>
 * Modified by Rachel Mant <git@dragonmux.network>
 * Koen De Vleeschauwer and Uwe Bonnes
 *
 * Rust conversion of blackmagic/src/target/cortexm.c (cortexm_run_stub), made
 * for the Swindle firmware. This file is a translation of that C source into
 * Rust and stays under the same license as the original Black Magic code
 * reproduced below.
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

//! Cortex-M flash stub runner.
//!
//! Executes on-target machine code routines (flash erase/write/CRC) and monitors
//! completion through the `bkpt` instruction the stub traps on.

use crate::arch::arm::ArmRegId;
use crate::stub_exit::{STUB_EXIT_OK, STUB_TIMEOUT_MS};
use crate::target::{CortexMAccess, HaltReason, RegId};

#[cfg(not(feature = "hosted"))]
use rust_esprit::delay_ms;
#[cfg(feature = "hosted")]
fn delay_ms(_a: u32) {
    std::thread::sleep(core::time::Duration::from_millis(_a as u64));
}

/// Index of `r0` in the Cortex-M register file (C `CORTEX_REG_R0`); the stub arguments
/// `xPSR.T`: the stub is Thumb code, so the core must resume in Thumb state.
const CORTEXM_XPSR_THUMB: u32 = 1 << 24;
/// Value written to the special register before a stub runs. Kept verbatim from the C runner
/// (`regs[19] = 1`, commented there as masking all interrupts) so the Rust path has the same
/// effect on the core.
const CORTEXM_STUB_SPECIAL: u32 = 1;
/// Encoded `bkpt` with immediate 0 (C `CORTEX_THUMB_BKPT`), the opcode the stubs trap with; the
/// immediate carries the stub's result, see [`run_stub`] / [`run_stub_ret`].
const CORTEX_THUMB_BKPT: u16 = 0xbe00;

/// Registers a stub run or a reset can destroy and must not leave changed if the core is to
/// be resumed, in restore order.
///
/// [`run_stub_ret_internal`] programs `r0..r3`, `sp`, `msp`, the TrustZone stack pointers and
/// limits, `pc`, `xpsr` and the special register (`CONTROL`), and the stub body is ordinary
/// AAPCS code on top of that. A reset destroys the same set (the stack pointers and limits,
/// `CONTROL` in both domains, `xpsr` and `pc` all come back as the reset vector leaves them),
/// and the two explicit `StateNs`/`StateS` copies the runner does not write are here for that
/// case -- a part with the security extension has them, a part without skips them
/// ([`RegSnapshot`] records which entries were readable).
///
/// What is deliberately absent: the stub's result register (see [`STUB_RESULT_REG`], read by
/// the caller *after* the run -- a restore would hand back the application's value instead)
/// and `r0..r3`/`r12`/`lr`, whose clobbering matches what the RISC-V runner does with
/// `a0..a7`/`t0..t6`; nothing resumes an interrupted context after a stub.
///
/// Without this, a stub that runs *outside* a flash session -- the `qCRC` stub behind
/// `compare-sections` -- left the application resuming on the stub's stack, at the stub's
/// `bkpt`, with the stub's `CONTROL`.
///
/// `Special` (the `DCRSR` selector for `CONTROL`) comes first because it is what decides
/// which bank a write to `Sp` lands in.
pub const ENV_REGS: &[RegId] = &[
    RegId::Arm(ArmRegId::Special),
    RegId::Sp,
    RegId::Arm(ArmRegId::Msp),
    RegId::Arm(ArmRegId::Psp),
    RegId::Arm(ArmRegId::MspNs),
    RegId::Arm(ArmRegId::PspNs),
    RegId::Arm(ArmRegId::MsplimNs),
    RegId::Arm(ArmRegId::PsplimNs),
    RegId::Arm(ArmRegId::StateNs),
    RegId::Arm(ArmRegId::MspS),
    RegId::Arm(ArmRegId::PspS),
    RegId::Arm(ArmRegId::MsplimS),
    RegId::Arm(ArmRegId::PsplimS),
    RegId::Arm(ArmRegId::StateS),
    RegId::Pc,
    RegId::Status,
];

/// A snapshot of a set of target registers: taken before something changes them, written back
/// after.
///
/// `regs` is the list that is read and restored (see [`ENV_REGS`]). A register
/// the core refuses to read -- a TrustZone bank on a part without the extension -- is simply
/// not saved, so a part whose feature set differs between capture and restore cannot leave
/// the snapshot half-applied.
#[derive(Debug, Clone, Copy)]
pub struct RegSnapshot {
    /// The register list this snapshot was taken from, restored in the same order.
    regs: &'static [RegId],
    /// Values as read, indexed like `regs`.
    values: [u32; RegSnapshot::CAPACITY],
    /// Bit `n` set: `regs[n]` was read and is worth writing back.
    saved: u32,
}

impl RegSnapshot {
    /// Entries a snapshot can hold; the two users are 14 and 16 registers long.
    pub const CAPACITY: usize = 24;

    /// Read `regs` from the halted core, `None` when it is not halted or answered for none.
    pub fn capture(cm: &CortexMAccess, regs: &'static [RegId]) -> Option<Self> {
        if !cm.halted() || regs.len() > Self::CAPACITY {
            return None;
        }
        let mut snapshot = Self {
            regs,
            values: [0; Self::CAPACITY],
            saved: 0,
        };
        for (index, reg) in regs.iter().enumerate() {
            let mut buf = [0u8; 4];
            if cm.reg_read(*reg, &mut buf).is_ok() {
                snapshot.values[index] = u32::from_le_bytes(buf);
                snapshot.saved |= 1 << index;
            }
        }
        (snapshot.saved != 0).then_some(snapshot)
    }

    /// Write the captured registers back, in the order they were read.
    pub fn restore(&self, cm: &CortexMAccess) {
        for (index, reg) in self.regs.iter().enumerate() {
            if self.saved & (1 << index) == 0 {
                continue;
            }
            let _ = cm.reg_write(*reg, &self.values[index].to_le_bytes());
        }
    }
}

/// Read the program counter (C `cortexm_pc_read()`): `DCRSR` selector `0x0f` through `DCRDR`,
/// which is what a core register read of register 15 does.
fn pc_read(cm: &CortexMAccess) -> Option<u32> {
    reg_read_u32(cm, RegId::Pc)
}

/// Run the stub at `loadaddr` with `r0..r3` and report whether it succeeded.
///
/// `true` means the stub ran to completion and published [`STUB_EXIT_OK`] (`bkpt #1`) at
/// its trap instruction; anything else -- a stub that reported failure
/// ([`crate::stub_exit::STUB_EXIT_FAIL`]), a failed run, a timeout -- is `false`. Stubs that
/// also return a value use [`run_stub_result`] so the value is only read after a successful exit.
pub fn run_stub(cm: &CortexMAccess, loadaddr: u32, r0: u32, r1: u32, r2: u32, r3: u32) -> bool {
    run_stub_ret(cm, loadaddr, r0, r1, r2, r3) == Some(STUB_EXIT_OK)
}

/// Run the stub at `loadaddr` with an explicit stack pointer and `r0..r3`, reporting whether it succeeded.
pub fn run_stub_with_stack(
    cm: &CortexMAccess,
    loadaddr: u32,
    stack: u32,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> bool {
    run_stub_ret_with_stack(cm, loadaddr, stack, r0, r1, r2, r3) == Some(STUB_EXIT_OK)
}

/// Register a stub publishes a computed result in, unless the stub documents another one
/// (`r1` in every stub Swindle ships, matching the C drivers' `target_reg_read(target, 1U, ...)`).
pub const STUB_RESULT_REG: RegId = RegId::Arg(1);

/// Run the stub at `loadaddr` with `r0..r3` and return the value it left in `result_reg`.
///
/// `None` means the stub did not report [`STUB_EXIT_OK`] (or the register could not be read),
/// so a result is never taken from a failed run.
pub fn run_stub_result(
    cm: &CortexMAccess,
    loadaddr: u32,
    result_reg: RegId,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u32> {
    if !run_stub(cm, loadaddr, r0, r1, r2, r3) {
        return None;
    }
    reg_read_u32(cm, result_reg)
}

/// Run the stub at `loadaddr` with an explicit stack pointer and `r0..r3`, returning the
/// value it left in `result_reg`; `None` means the run failed (see [`run_stub_result`]).
// Stub entry takes 4 register parameters alongside target, address, stack, and result_reg.
#[allow(clippy::too_many_arguments)]
pub fn run_stub_with_stack_result(
    cm: &CortexMAccess,
    loadaddr: u32,
    stack: u32,
    result_reg: RegId,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u32> {
    if !run_stub_with_stack(cm, loadaddr, stack, r0, r1, r2, r3) {
        return None;
    }
    reg_read_u32(cm, result_reg)
}

/// Read one register as a `u32` (`target_reg_read()`), `None` on a read error.
fn reg_read_u32(cm: &CortexMAccess, reg: RegId) -> Option<u32> {
    let mut buf = [0u8; 4];
    cm.reg_read(reg, &mut buf).ok()?;
    Some(u32::from_le_bytes(buf))
}

/// Run the stub at `loadaddr` with `r0..r3` and return the `bkpt` immediate it trapped with.
fn run_stub_ret(
    cm: &CortexMAccess,
    loadaddr: u32,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u8> {
    run_stub_ret_internal(cm, loadaddr, None, r0, r1, r2, r3)
}

/// Run the stub at `loadaddr` with an explicit stack pointer and `r0..r3`, returning the `bkpt` immediate.
fn run_stub_ret_with_stack(
    cm: &CortexMAccess,
    loadaddr: u32,
    stack: u32,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u8> {
    run_stub_ret_internal(cm, loadaddr, Some(stack), r0, r1, r2, r3)
}

/// Dump what the core was doing when a stub run did not report success.
///
/// `BFAR`/`MMFAR` are only meaningful when their `VALID` bits are set, but they cost two
/// reads and name the offending address in the common "the stub touched something it is
/// not allowed to" case.
fn report_stub_fault(cm: &CortexMAccess, what: &str, loadaddr: u32) {
    use crate::arch::arm::cortexm_registers::{
        CORTEXM_BFAR, CORTEXM_CFSR, CORTEXM_HFSR, CORTEXM_MMFAR,
    };
    let pc = pc_read(cm).unwrap_or(0);
    let (r0, r1, r2, r3) = (
        reg_read_u32(cm, RegId::Arg(0)).unwrap_or(0),
        reg_read_u32(cm, RegId::Arg(1)).unwrap_or(0),
        reg_read_u32(cm, RegId::Arg(2)).unwrap_or(0),
        reg_read_u32(cm, RegId::Arg(3)).unwrap_or(0),
    );
    let lr = reg_read_u32(cm, RegId::RetAddr).unwrap_or(0);
    let cfsr = cm.read32(CORTEXM_CFSR);
    let hfsr = cm.read32(CORTEXM_HFSR);
    let bfar = cm.read32(CORTEXM_BFAR);
    let mmfar = cm.read32(CORTEXM_MMFAR);
    crate::bmpwarning!(
        "stub {}! entry=0x{:x} pc=0x{:x} lr=0x{:x} r0=0x{:x} r1=0x{:x} r2=0x{:x} r3=0x{:x}\n",
        what,
        loadaddr,
        pc,
        lr,
        r0,
        r1,
        r2,
        r3
    );
    crate::bmpwarning!(
        "stub {}! cfsr=0x{:x} hfsr=0x{:x} bfar=0x{:x} mmfar=0x{:x}\n",
        what,
        cfsr,
        hfsr,
        bfar,
        mmfar
    );
}

fn run_stub_ret_internal(
    cm: &CortexMAccess,
    loadaddr: u32,
    stack: Option<u32>,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u8> {
    // Take the environment first: everything below changes it, and `report_stub_fault()` wants
    // to see the *post-run* core, so the snapshot cannot be taken any later than this.
    let saved = RegSnapshot::capture(cm, ENV_REGS);
    let result = run_stub_ret_body(cm, loadaddr, stack, r0, r1, r2, r3);
    // The body keeps its own early returns (`?`); the restore happens on all of them here.
    if let Some(saved) = saved {
        saved.restore(cm);
    }
    result
}

/// The stub runner itself: everything [`run_stub_ret_internal`] does between the capture and
/// the restore.
fn run_stub_ret_body(
    cm: &CortexMAccess,
    loadaddr: u32,
    stack: Option<u32>,
    r0: u32,
    r1: u32,
    r2: u32,
    r3: u32,
) -> Option<u8> {
    if cm.target().is_null() {
        return None;
    }

    // Set argument registers r0..r3 directly
    cm.reg_write(RegId::Arg(0), &r0.to_le_bytes()).ok()?;
    cm.reg_write(RegId::Arg(1), &r1.to_le_bytes()).ok()?;
    cm.reg_write(RegId::Arg(2), &r2.to_le_bytes()).ok()?;
    cm.reg_write(RegId::Arg(3), &r3.to_le_bytes()).ok()?;

    if let Some(sp_val) = stack
        && sp_val != 0
    {
        cm.reg_write(RegId::Sp, &sp_val.to_le_bytes()).ok()?;
        cm.reg_write(ArmRegId::Msp, &sp_val.to_le_bytes()).ok()?;
        if cm.has_trustzone() {
            cm.reg_write(ArmRegId::MspNs, &sp_val.to_le_bytes()).ok()?;
            cm.reg_write(ArmRegId::MspS, &sp_val.to_le_bytes()).ok()?;
            cm.reg_write(ArmRegId::MsplimNs, &0u32.to_le_bytes()).ok()?;
            cm.reg_write(ArmRegId::MsplimS, &0u32.to_le_bytes()).ok()?;
            cm.reg_write(ArmRegId::PsplimNs, &0u32.to_le_bytes()).ok()?;
            cm.reg_write(ArmRegId::PsplimS, &0u32.to_le_bytes()).ok()?;
        }
    }
    cm.reg_write(RegId::Pc, &loadaddr.to_le_bytes()).ok()?;
    cm.reg_write(RegId::Status, &CORTEXM_XPSR_THUMB.to_le_bytes())
        .ok()?;
    cm.reg_write(ArmRegId::Special, &CORTEXM_STUB_SPECIAL.to_le_bytes())
        .ok()?;

    if cm.check_error() {
        return None;
    }

    // Execute the stub.
    cm.halt_resume(false);
    if cm.check_error() {
        return None;
    }

    let mut reason = HaltReason::Running;
    let mut timed_out = true;
    for i in 0..(STUB_TIMEOUT_MS + 16) {
        reason = cm.halt_poll().0;
        if reason != HaltReason::Running {
            timed_out = false;
            break;
        }
        if i >= 16 {
            delay_ms(1);
        }
    }

    if timed_out {
        // Yank a hung stub back so the core is left halted rather than spinning.
        cm.halt_request();
        report_stub_fault(cm, "timed out", loadaddr);
        return None;
    }
    if reason != HaltReason::Breakpoint {
        report_stub_fault(cm, "not breakpoint", loadaddr);
        return None;
    }

    let Some(pc) = pc_read(cm) else {
        crate::bmpwarning!("stub failed to read pc!\n");
        return None;
    };
    let instruction = cm.read16(pc);
    if instruction & 0xff00 != CORTEX_THUMB_BKPT {
        crate::bmpwarning!(
            "stub not bkpt insn! pc=0x{:x}, insn=0x{:x}\n",
            pc,
            instruction
        );
        return None;
    }

    let imm = (instruction & 0xff) as u8;
    if imm != STUB_EXIT_OK {
        let r0 = reg_read_u32(cm, RegId::Arg(0)).unwrap_or(0);
        let lr = reg_read_u32(cm, RegId::RetAddr).unwrap_or(0);
        crate::bmpwarning!(
            "stub bkpt imm != STUB_EXIT_OK! imm={} r0=0x{:x} lr=0x{:x}\n",
            imm as u32,
            r0,
            lr
        );
    }
    Some(imm)
}
