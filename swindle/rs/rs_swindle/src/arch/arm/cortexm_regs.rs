/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2012-2020  Black Sphere Technologies Ltd.
 * Written by Gareth McMullin <gareth@blacksphere.co.nz>,
 * Copyright (C) 2022-2023 1BitSquared <info@1bitsquared.com>
 * Modified by Rachel Mant <git@dragonmux.network>
 * Koen De Vleeschauwer and Uwe Bonnes
 *
 * Rust port of the `DCRSR`/`DCRDR` register-file transfers of
 * `blackmagic/src/target/cortexm.c`, made for the Swindle firmware. This file is derived
 * from that C source and stays under the same license as the original Black Magic code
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

//! Cortex-M banked register file transfers (`DCRSR` / `DCRDR`).

use core::ffi::c_void;

use super::c_seam::{debug_access_setup, dp_reg_read, dp_reg_write};
use super::cortex::{AccessPort, CORTEXM_TOPT_FLAVOUR_FLOAT, CORTEXM_TOPT_TRUSTZONE};
use super::cortexm::ap_of;
use super::cortexm_registers::*;
use crate::target::reg_id::resolve_in_slice;
use crate::target::{RegDesc, RegId, Target, TargetError, TargetView};

/// Wait until DHCSR.S_REGRDY is set (register transfer complete).
fn wait_regrdy(ap: *mut AccessPort) -> Result<(), TargetError> {
    for _ in 0..100 {
        let dhcsr = dp_reg_read(ap, DB_DHCSR).map_err(|_| TargetError::AccessFault)?;
        if (dhcsr & CORTEXM_DHCSR_S_REGRDY) != 0 {
            return Ok(());
        }
    }
    Err(TargetError::Timeout)
}

/// Read one register through DCRSR/DCRDR.
fn read_one_reg(ap: *mut AccessPort, selector: u16) -> Result<u32, TargetError> {
    dp_reg_write(ap, DB_DCRSR, u32::from(selector)).map_err(|_| TargetError::AccessFault)?;
    wait_regrdy(ap)?;
    dp_reg_read(ap, DB_DCRDR).map_err(|_| TargetError::AccessFault)
}

/// Write one register through DCRDR/DCRSR.
fn write_one_reg(ap: *mut AccessPort, selector: u16, value: u32) -> Result<(), TargetError> {
    dp_reg_write(ap, DB_DCRDR, value).map_err(|_| TargetError::AccessFault)?;
    dp_reg_write(ap, DB_DCRSR, CORTEXM_DCRSR_REG_WRITE | u32::from(selector))
        .map_err(|_| TargetError::AccessFault)?;
    wait_regrdy(ap)
}

/// Read the program counter through banked DCRSR/DCRDR (C `cortexm_pc_read()`).
pub(super) fn pc_read(target: *mut Target) -> Result<u32, TargetError> {
    let ap = ap_of(target);
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let selector = resolve_reg(TargetView::new(target).options(), RegId::Pc)?;
    read_one_reg(ap, selector)
}

/// Write the program counter through banked DCRDR/DCRSR (C `cortexm_pc_write()`).
pub(super) fn pc_write(target: *mut Target, pc: u32) -> Result<(), TargetError> {
    let ap = ap_of(target);
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let selector = resolve_reg(TargetView::new(target).options(), RegId::Pc)?;
    write_one_reg(ap, selector, pc)
}

/// How many 32-bit registers the file holds for a target with `options` (C `regs_size` / 4).
fn reg_count(options: u32) -> usize {
    let mut count = CORTEXM_BASE_REGS.len() + CORTEXM_SYS_REGS.len();
    if options & CORTEXM_TOPT_TRUSTZONE != 0 {
        count += CORTEXM_TRUSTZONE_REGS.len();
    }
    if options & CORTEXM_TOPT_FLAVOUR_FLOAT != 0 {
        count += CORTEXM_FPU_REGS.len();
    }
    count
}

fn read_desc_sequence(
    ap: *mut AccessPort,
    slice: &[RegDesc],
    values: &mut [u32],
) -> Result<(), TargetError> {
    for (desc, value) in slice
        .iter()
        .filter(|d| d.in_g_packet)
        .zip(values.iter_mut())
    {
        *value = read_one_reg(ap, desc.hw_selector)?;
    }
    Ok(())
}

fn write_desc_sequence(
    ap: *mut AccessPort,
    slice: &[RegDesc],
    values: &[u32],
) -> Result<(), TargetError> {
    for (desc, value) in slice.iter().filter(|d| d.in_g_packet).zip(values.iter()) {
        write_one_reg(ap, desc.hw_selector, *value)?;
    }
    Ok(())
}

/// Walk every register table, reading into `regs` (C `regs_read_hook()`).
pub(super) fn regs_read_into(target: *mut Target, regs: &mut [u32]) -> Result<(), TargetError> {
    let ap = ap_of(target);
    let options = TargetView::new(target).options();
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let mut offset = 0;
    for table in [&CORTEXM_BASE_REGS[..], &CORTEXM_SYS_REGS[..]] {
        let end = (offset + table.len()).min(regs.len());
        if offset >= end {
            return Ok(());
        }
        read_desc_sequence(ap, table, &mut regs[offset..end])?;
        offset = end;
    }
    if options & CORTEXM_TOPT_TRUSTZONE != 0 {
        let end = (offset + CORTEXM_TRUSTZONE_REGS.len()).min(regs.len());
        if offset < end {
            read_desc_sequence(ap, &CORTEXM_TRUSTZONE_REGS, &mut regs[offset..end])?;
            offset = end;
        }
    }
    if options & CORTEXM_TOPT_FLAVOUR_FLOAT != 0 {
        let end = (offset + CORTEXM_FPU_REGS.len()).min(regs.len());
        if offset < end {
            read_desc_sequence(ap, &CORTEXM_FPU_REGS, &mut regs[offset..end])?;
        }
    }
    Ok(())
}

/// Walk every register table, writing from `regs` (C `regs_write_hook()`).
pub(super) fn regs_write_from(target: *mut Target, regs: &[u32]) -> Result<(), TargetError> {
    let ap = ap_of(target);
    let options = TargetView::new(target).options();
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let mut offset = 0;
    for table in [&CORTEXM_BASE_REGS[..], &CORTEXM_SYS_REGS[..]] {
        let end = (offset + table.len()).min(regs.len());
        if offset >= end {
            return Ok(());
        }
        write_desc_sequence(ap, table, &regs[offset..end])?;
        offset = end;
    }
    if options & CORTEXM_TOPT_TRUSTZONE != 0 {
        let end = (offset + CORTEXM_TRUSTZONE_REGS.len()).min(regs.len());
        if offset < end {
            write_desc_sequence(ap, &CORTEXM_TRUSTZONE_REGS, &regs[offset..end])?;
            offset = end;
        }
    }
    if options & CORTEXM_TOPT_FLAVOUR_FLOAT != 0 {
        let end = (offset + CORTEXM_FPU_REGS.len()).min(regs.len());
        if offset < end {
            write_desc_sequence(ap, &CORTEXM_FPU_REGS, &regs[offset..end])?;
        }
    }
    Ok(())
}

/// Read the whole register file into `dest` (`g` packet layout).
pub(crate) fn regs_read(target: *mut Target, dest: &mut [u8]) -> Result<(), TargetError> {
    let count = reg_count(TargetView::new(target).options());
    if dest.len() < count * core::mem::size_of::<u32>() {
        return Err(TargetError::InternalError);
    }
    let mut regs = [0u32; CORTEXM_MAX_REG_COUNT];
    regs_read_into(target, &mut regs[..count])?;
    for (word, chunk) in regs[..count].iter().zip(dest.chunks_exact_mut(4)) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    Ok(())
}

/// Write the whole register file from `data` (`G` packet layout).
pub(crate) fn regs_write(target: *mut Target, data: &[u8]) -> Result<(), TargetError> {
    let count = reg_count(TargetView::new(target).options());
    if data.len() < count * core::mem::size_of::<u32>() {
        return Err(TargetError::InternalError);
    }
    let mut regs = [0u32; CORTEXM_MAX_REG_COUNT];
    for (word, chunk) in regs[..count].iter_mut().zip(data.chunks_exact(4)) {
        *word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    regs_write_from(target, &regs[..count])
}

/// Resolve a [`RegId`] to a Cortex-M `DCRSR` selector for `options`, or `Err(TargetError::Unsupported)`.
pub(crate) fn resolve_reg(options: u32, id: RegId) -> Result<u16, TargetError> {
    let canonical = match id {
        RegId::Arg(n) if n < 4 => RegId::Gpr(n),
        RegId::Gpr(13) => RegId::Sp,
        RegId::Gpr(14) => RegId::RetAddr,
        RegId::Gpr(15) => RegId::Pc,
        other => other,
    };

    if let Some(sel) = resolve_in_slice(&CORTEXM_BASE_REGS, canonical, 0)
        .or_else(|| resolve_in_slice(&CORTEXM_SYS_REGS, canonical, 0))
    {
        return Ok(sel);
    }

    let has_tz = (options & CORTEXM_TOPT_TRUSTZONE) != 0;
    if has_tz {
        if let Some(sel) = resolve_in_slice(&CORTEXM_TRUSTZONE_REGS, canonical, 0) {
            return Ok(sel);
        }
    }

    if (options & CORTEXM_TOPT_FLAVOUR_FLOAT) != 0 {
        let fpu_gdb_base = 29
            + if has_tz {
                CORTEXM_TRUSTZONE_REGS.len() as u32
            } else {
                0
            };
        if let Some(sel) = resolve_in_slice(&CORTEXM_FPU_REGS, canonical, fpu_gdb_base) {
            return Ok(sel);
        }
    }

    Err(TargetError::Unsupported)
}

/// Read one register by [`RegId`] (C `cortexm_reg_read` hook).
pub(crate) fn reg_read(
    target: *mut Target,
    reg: RegId,
    data: *mut c_void,
    max: usize,
) -> Result<usize, TargetError> {
    if data.is_null() || max < core::mem::size_of::<u32>() {
        return Err(TargetError::InternalError);
    }
    let selector = resolve_reg(TargetView::new(target).options(), reg)?;
    let ap = ap_of(target);
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let value = read_one_reg(ap, selector)?;
    unsafe {
        data.cast::<u32>().write_unaligned(value);
    }
    Ok(core::mem::size_of::<u32>())
}

/// Write one register by [`RegId`] (C `cortexm_reg_write` hook).
pub(crate) fn reg_write(
    target: *mut Target,
    reg: RegId,
    data: *const c_void,
    max: usize,
) -> Result<usize, TargetError> {
    if data.is_null() || max < core::mem::size_of::<u32>() {
        return Err(TargetError::InternalError);
    }
    let selector = resolve_reg(TargetView::new(target).options(), reg)?;
    let ap = ap_of(target);
    debug_access_setup(ap).map_err(|_| TargetError::AccessFault)?;
    let value = unsafe { data.cast::<u32>().read_unaligned() };
    write_one_reg(ap, selector, value)?;
    Ok(core::mem::size_of::<u32>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xpsr_maps_to_selector_16_at_gdb_25_and_bulk_16() {
        assert_eq!(CORTEXM_BASE_REGS[16].id, RegId::Status);
        assert_eq!(resolve_reg(0, RegId::Status), Ok(0x10));
        assert_eq!(resolve_reg(0, RegId::Gdb(25)), Ok(0x10));
    }

    #[test]
    fn gdb_gap_16_through_24_is_unsupported() {
        for reg in 16..=24 {
            assert_eq!(
                resolve_reg(0, RegId::Gdb(reg)),
                Err(TargetError::Unsupported)
            );
        }
    }

    #[test]
    fn absent_optional_features_return_unsupported() {
        assert_eq!(
            resolve_reg(0, ArmRegId::Fpscr.into()),
            Err(TargetError::Unsupported)
        );
        assert_eq!(resolve_reg(0, RegId::Fpr(0)), Err(TargetError::Unsupported));
        assert_eq!(
            resolve_reg(0, ArmRegId::MspNs.into()),
            Err(TargetError::Unsupported)
        );
        assert_eq!(
            resolve_reg(0, crate::arch::riscv::RiscvRegId::Csr(0x300).into()),
            Err(TargetError::Unsupported)
        );
    }

    #[test]
    fn fpu_and_trustzone_gdb_offsets_compose() {
        assert_eq!(
            resolve_reg(CORTEXM_TOPT_FLAVOUR_FLOAT, RegId::Gdb(29)),
            Ok(0x21)
        );
        assert_eq!(
            resolve_reg(CORTEXM_TOPT_FLAVOUR_FLOAT, RegId::Gdb(30)),
            Ok(0x40)
        );
        let both = CORTEXM_TOPT_TRUSTZONE | CORTEXM_TOPT_FLAVOUR_FLOAT;
        assert_eq!(resolve_reg(both, ArmRegId::MspNs.into()), Ok(0x18));
        assert_eq!(resolve_reg(both, RegId::Gdb(29)), Ok(0x18));
        assert_eq!(resolve_reg(both, RegId::Gdb(39)), Ok(0x21));
        assert_eq!(resolve_reg(both, RegId::Gdb(40)), Ok(0x40));
    }
}
