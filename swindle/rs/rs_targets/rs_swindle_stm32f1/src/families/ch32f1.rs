/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2022 1BitSquared <info@1bitsquared.com>
 * Written by mean00 <fixounet@free.fr>
 *
 * Rust port of blackmagic/src/target/ch32f1.c, made for the Swindle firmware. This file
 * is derived from that C source and stays under the same license as the original Black
 * Magic code reproduced below.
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

//! WCH CH32F103 driver: an STM32F1 medium-density clone with a second, "fast" flash mode.
//!
//! The plain FPEC path is too slow on these parts, so programming goes through a 128 byte
//! write buffer: the buffer is filled at the target address, loaded with one control bit
//! and then committed by *reading* the word at `addr ^ 0x100` and writing it to the magic
//! register. The buffer only latches when no SWD traffic is in flight, which is why the
//! driver waits for the page to read back erased before touching it.
//!
//! Everything else (attach, detach, memory map, `mon` commands) comes from [`F1Driver`],
//! which is told to route erase/write here by `F1Driver::with_ch32_fast()`.
//!
//! The C driver configured no DBGMCU freeze bits (it never called
//! `stm32f1_configure_dbgmcu()`); going through [`F1Driver`] does, and the part answers at
//! the STM32F1 DBGMCU block this probe reads its id from, so the watchdogs stay frozen while
//! the core is halted just like on the parts `stm32f1.c` drove.

use super::f1::F1Driver;
use crate::flashstub_ch32f1_write::{CH32F1_WRITE_BIN, CH32F1_WRITE_BIN_LEN};
use crate::registers::*;
use crate::stm32_parts::DRIVER_NAME_CH32F1;
use rsbmp::gdb_println;
use rsbmp::target::{CortexMAccess, delay_ms};

/// FPEC register that takes the two unlock keys of the fast mode (C `FLASH_MODEKEYR`).
const FPEC_MODEKEYR: u32 = FPEC_BASE + 0x24;
/// FPEC register that commits a buffered operation (C `FLASH_MAGIC`).
const FPEC_MAGIC: u32 = FPEC_BASE + 0x34;

/// Fast-mode lock bit: set while the fast mode is locked.
const FPEC_CTRL_FLOCK: u32 = 1 << 15;
/// Fast page erase.
const FPEC_CTRL_FTER: u32 = 1 << 17;

/// Bytes the write buffer of the fast mode holds (one fast-mode page).
pub const PAGE_SIZE: usize = 128;
/// Standard page erase unit (1 KiB = 8 fast pages) exposed to the flash manager.
pub const ERASE_BLOCK_SIZE: usize = 1024;
/// Where the write stub is loaded in target SRAM (above the CRC stub window).
const STUB_ADDR: u32 = SRAM_BASE + 0x800;
/// The magic word is read from the programmed address XORed with this.
const MAGIC_OFFSET: u32 = 0x100;

/// Factory flash size register, a 16 bit KiB value.
const FLASH_SIZE: u32 = 0x1fff_f7e0;
/// Size of the flash size register field.
const FLASH_SIZE_MASK: u32 = 0xffff;
/// Flash size assumed for the parts that report 0 there (CH32F103C8T6 on Blue Pill boards).
const FLASH_SIZE_FALLBACK_KIB: usize = 64;
/// SRAM size of the part.
const RAM_SIZE: usize = 0x5000;

/// Device id the CH32F103 shares with the STM32F1 medium-density parts.
const DEVICE_ID: u16 = 0x410;
/// Core revision that tells a CH32F103 apart from an STM32F1 medium-density part.
const REVISION_ID: u32 = 0x2000;
/// Shift of the core revision inside `DBGMCU_IDCODE`.
const REVISION_SHIFT: u32 = 16;

const _: () = assert!(
    STUB_ADDR + align_up(CH32F1_WRITE_BIN_LEN as u32, 4) + ERASE_BLOCK_SIZE as u32
        <= SRAM_BASE + RAM_SIZE as u32
);

/// `value` rounded up to the next multiple of `align` (a power of two).
const fn align_up(value: u32, align: u32) -> u32 {
    (value + align - 1) & !(align - 1)
}

/// Probe a CH32F103 (C `ch32f1_probe()`).
pub fn probe(cm: &mut CortexMAccess) -> Option<F1Driver> {
    let cpuid_partno = cm.cpuid() & CORTEX_CPUID_PARTNO_MASK;
    if cpuid_partno != CORTEX_M3 {
        return None;
    }

    let idcode = cm.read32(F1_DBGMCU_IDCODE);
    // The device id is the STM32F1 medium-density one; only the revision and the working
    // fast-mode lock bit below tell the CH32 apart.
    if (idcode & IDCODE_DEV_ID_MASK) as u16 != DEVICE_ID || idcode >> REVISION_SHIFT != REVISION_ID
    {
        return None;
    }
    // Not a CH32: the fast-mode lock cannot be released on a plain STM32F1.
    if !has_fast_unlock(cm) {
        return None;
    }

    let signature = cm.read32(FLASH_SIZE) & FLASH_SIZE_MASK;
    let flash_kib = if signature == 0 {
        gdb_println!("CH32: FLASHSIZE = 0, assuming CH32F103C8T6 (64 KiB)");
        FLASH_SIZE_FALLBACK_KIB
    } else {
        signature as usize
    };

    // No target options: the part neither programs 32 bits at a time nor allows memory
    // access while the core runs (same as the C driver).
    F1Driver::new(
        DRIVER_NAME_CH32F1,
        DEVICE_ID,
        cpuid_partno,
        F1_DBGMCU_CONFIG,
        false,
        false,
        0,
    )
    .with_ram(RAM_SIZE)
    .with_flash(flash_kib * KIB, ERASE_BLOCK_SIZE)
    .with_ch32_fast()
    .finish(cm)
}

/// Check that the fast mode exists and can be unlocked; leaves the controller unlocked
/// (C `ch32f1_has_fast_unlock()`).
fn has_fast_unlock(cm: &mut CortexMAccess) -> bool {
    // Raise the fast lock bit, which only a CH32 can do, and wait for it to stick: the
    // controller is timing sensitive.
    ctrl_set(cm, FPEC_CTRL_FLOCK);
    delay_ms(1);
    if cm.read32(FPEC_CTRL) & FPEC_CTRL_FLOCK == 0 {
        return false;
    }

    unlock_keys(cm, FPEC_KEY);
    delay_ms(1);
    unlock_keys(cm, FPEC_MODEKEYR);
    delay_ms(1);
    cm.read32(FPEC_CTRL) & FPEC_CTRL_FLOCK == 0
}

/// Send the two unlock keys to the FPEC register `addr`.
fn unlock_keys(cm: &mut CortexMAccess, addr: u32) {
    cm.write32(addr, FPEC_KEY1);
    cm.write32(addr, FPEC_KEY2);
}

/// Enter the fast mode: the stock unlock, then the fast-mode unlock (C
/// `ch32f1_flash_unlock()`).
fn fast_unlock(cm: &mut CortexMAccess) -> bool {
    unlock_keys(cm, FPEC_KEY);
    unlock_keys(cm, FPEC_MODEKEYR);
    let ctrl = cm.read32(FPEC_CTRL);
    // The fast mode needs both layers of lock released (datasheet 24.4.5): the stock LOCK
    // (bit 7) gates every FPEC register write, so a stuck LOCK would silently drop the
    // FTPG/STRT writes that follow.
    if ctrl & (FPEC_CTRL_FLOCK | FPEC_LOCK) != 0 {
        gdb_println!("CH32: fast unlock failed, cr: 0x", Hex(ctrl));
        return false;
    }
    true
}

/// Lock both the stock and the fast mode again (C `ch32f1_flash_lock()`): the two lock
/// bits have to be set in the same write, otherwise `FLOCK` reads back clear.
fn fast_lock(cm: &mut CortexMAccess) -> bool {
    ctrl_set(cm, FPEC_LOCK | FPEC_CTRL_FLOCK);
    let ctrl = cm.read32(FPEC_CTRL);
    if ctrl & FPEC_CTRL_FLOCK == 0 {
        gdb_println!("CH32: fast lock failed, cr: 0x", Hex(ctrl));
    }
    ctrl & FPEC_CTRL_FLOCK != 0
}

/// Set `value` in the FPEC control register.
fn ctrl_set(cm: &mut CortexMAccess, value: u32) {
    let ctrl = cm.read32(FPEC_CTRL);
    cm.write32(FPEC_CTRL, ctrl | value);
}

/// Poll the status register until the controller is idle.
fn busy_wait(cm: &mut CortexMAccess) -> bool {
    loop {
        let status = cm.read32(FPEC_STATUS);
        if cm.check_error() {
            return false;
        }
        if status & FPEC_STATUS_BSY == 0 {
            return true;
        }
    }
}

/// Poll the status register until the end-of-operation flag is set.
fn eop_wait(cm: &mut CortexMAccess) -> bool {
    loop {
        let status = cm.read32(FPEC_STATUS);
        if cm.check_error() {
            return false;
        }
        if status & FPEC_STATUS_EOP != 0 {
            return true;
        }
    }
}

/// Commit the buffered operation at `addr`: writing the word found at `addr ^ 0x100` into
/// the magic register is what actually starts it (C `ch32f1_write_magic()`).
fn write_magic(cm: &mut CortexMAccess, addr: u32) {
    let magic = cm.read32(addr ^ MAGIC_OFFSET);
    cm.write32(FPEC_MAGIC, magic);
}

/// Erase `[addr, addr + len)` using 1 KiB standard `PER` (datasheet 24.4.4) for aligned
/// 1 KiB blocks and 128 B fast `FTER` (datasheet 24.4.7) for any unaligned tail.
pub(crate) fn erase(cm: &mut CortexMAccess, addr: u32, len: usize) -> bool {
    if !fast_unlock(cm) {
        gdb_println!("CH32: unlock failed");
        return false;
    }
    // Datasheet 24.4.7 step 2: make sure no previous operation is still running before
    // starting erasure.
    if !busy_wait(cm) {
        gdb_println!("CH32: flash busy before erase");
        fast_lock(cm);
        return false;
    }

    let mut offset = 0;
    let mut ok = true;
    while ok && offset < len {
        let cur = addr + offset as u32;
        if cur.is_multiple_of(ERASE_BLOCK_SIZE as u32) && len - offset >= ERASE_BLOCK_SIZE {
            cm.write32(FPEC_CTRL, FPEC_PER);
            cm.write32(FPEC_ADDR, cur);
            cm.write32(FPEC_CTRL, FPEC_PER | FPEC_STRT);
            ok = eop_wait(cm);
            cm.write32(FPEC_STATUS, FPEC_STATUS_EOP);
            cm.write32(FPEC_CTRL, 0);
            offset += ERASE_BLOCK_SIZE;
        } else {
            cm.write32(FPEC_CTRL, FPEC_CTRL_FTER);
            cm.write32(FPEC_ADDR, cur);
            cm.write32(FPEC_CTRL, FPEC_CTRL_FTER | FPEC_STRT);
            ok = eop_wait(cm);
            cm.write32(FPEC_STATUS, FPEC_STATUS_EOP);
            cm.write32(FPEC_CTRL, 0);
            write_magic(cm, cur);
            offset += PAGE_SIZE;
        }
    }

    // The controller is locked again whatever the outcome, as in the C driver.
    let status = cm.read32(FPEC_STATUS);
    fast_lock(cm);
    if status & FPEC_STATUS_ERROR_MASK != 0 {
        gdb_println!("CH32: flash erase error 0x", Hex(status));
    }
    ok && status & FPEC_STATUS_ERROR_MASK == 0
}

/// Erased-page padding bytes stored in `.rodata` (avoids a stack buffer for partial tails).
const ERASED_PAGE: [u8; PAGE_SIZE] = [0xff; PAGE_SIZE];

/// Program `data` at `dest` via the in-SRAM fast-mode flashstub (`CH32F1_WRITE_BIN`).
pub(crate) fn write(cm: &mut CortexMAccess, dest: u32, data: &[u8]) -> bool {
    if data.is_empty() {
        return true;
    }
    if !fast_unlock(cm) {
        gdb_println!("CH32: cannot fast unlock");
        return false;
    }

    let buffer_addr = STUB_ADDR + align_up(CH32F1_WRITE_BIN_LEN as u32, 4);
    cm.mem_write(STUB_ADDR, &CH32F1_WRITE_BIN);

    let mut ok = true;

    for (index, chunk) in data.chunks(ERASE_BLOCK_SIZE).enumerate() {
        let addr = dest + (index * ERASE_BLOCK_SIZE) as u32;
        let full_len = chunk.len() & !(PAGE_SIZE - 1);
        if full_len != 0 {
            cm.mem_write(buffer_addr, &chunk[..full_len]);
        }

        let aligned_len = if chunk.len() == full_len {
            full_len
        } else {
            let tail_len = chunk.len() - full_len;
            cm.mem_write(buffer_addr + full_len as u32, &chunk[full_len..]);
            cm.mem_write(buffer_addr + chunk.len() as u32, &ERASED_PAGE[tail_len..]);
            full_len + PAGE_SIZE
        };

        if !cm.run_stub(STUB_ADDR + 1, addr, buffer_addr, aligned_len as u32, 0) {
            ok = false;
            break;
        }
    }

    let status = cm.read32(FPEC_STATUS);
    fast_lock(cm);
    if !ok || status & FPEC_STATUS_ERROR_MASK != 0 {
        gdb_println!("CH32: flash write error 0x", Hex(status));
        return false;
    }

    true
}
