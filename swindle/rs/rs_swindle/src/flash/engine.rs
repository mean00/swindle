//! Flash backend dispatch and execution engine for target flash programming.

use super::driver::{FlashDriver, FlashError, FlashOperation};
use super::geometry::FlashGeometry;
use super::manager::{FlashManager, FlashRegion};
use crate::sync_cell::SyncCell;
use crate::target::{CortexMAccess, FlashDesc, Target, TargetDriver};

fn set_flash_mode(target: *mut Target, enter: bool) -> bool {
    if target.is_null() {
        return false;
    }
    unsafe {
        if (*target).flash_mode == enter {
            return true;
        }
        if !(*target).enter_flash_mode_stub
            && let Some(d) = crate::target::driver_for(target)
        {
            d.reset();
        }
        (*target).flash_mode = enter;
        true
    }
}

struct FlashOps {
    prepare: fn(*mut Target, FlashOperation) -> bool,
    erase: fn(*mut Target, u32, usize) -> bool,
    write: fn(*mut Target, u32, &[u8]) -> bool,
    done: fn(*mut Target) -> bool,
}

fn arm_prepare(t: *mut Target, op: FlashOperation) -> bool {
    crate::arch::arm::driver_registry::active_driver_for(t)
        .is_some_and(|d| d.flash_prepare(&mut CortexMAccess::new(t), op))
}

fn arm_erase(t: *mut Target, addr: u32, len: usize) -> bool {
    crate::arch::arm::driver_registry::active_driver_for(t)
        .is_some_and(|d| d.flash_erase(&mut CortexMAccess::new(t), addr, len))
}

fn arm_write(t: *mut Target, dest: u32, data: &[u8]) -> bool {
    crate::arch::arm::driver_registry::active_driver_for(t)
        .is_some_and(|d| d.flash_write(&mut CortexMAccess::new(t), dest, data))
}

fn arm_done(t: *mut Target) -> bool {
    crate::arch::arm::driver_registry::active_driver_for(t)
        .is_some_and(|d| d.flash_done(&mut CortexMAccess::new(t)))
}

fn riscv_prepare(t: *mut Target, op: FlashOperation) -> bool {
    let Some(hart) = crate::arch::riscv::get_riscv_hart(t) else {
        return false;
    };
    crate::arch::riscv::driver_registry::active_driver().is_some_and(|d| d.flash_prepare(hart, op))
}

fn riscv_erase(t: *mut Target, addr: u32, len: usize) -> bool {
    let Some(hart) = crate::arch::riscv::get_riscv_hart(t) else {
        return false;
    };
    crate::arch::riscv::driver_registry::active_driver()
        .is_some_and(|d| d.flash_erase(hart, addr, len))
}

fn riscv_write(t: *mut Target, dest: u32, data: &[u8]) -> bool {
    let Some(hart) = crate::arch::riscv::get_riscv_hart(t) else {
        return false;
    };
    crate::arch::riscv::driver_registry::active_driver()
        .is_some_and(|d| d.flash_write(hart, dest, data))
}

fn riscv_done(t: *mut Target) -> bool {
    let Some(hart) = crate::arch::riscv::get_riscv_hart(t) else {
        return false;
    };
    crate::arch::riscv::driver_registry::active_driver().is_some_and(|d| d.flash_done(hart))
}

static ARM_FLASH_OPS: FlashOps = FlashOps {
    prepare: arm_prepare,
    erase: arm_erase,
    write: arm_write,
    done: arm_done,
};

static RISCV_FLASH_OPS: FlashOps = FlashOps {
    prepare: riscv_prepare,
    erase: riscv_erase,
    write: riscv_write,
    done: riscv_done,
};

#[inline]
fn check_driver(ok: bool) -> Result<(), FlashError> {
    if ok {
        Ok(())
    } else {
        Err(FlashError::DriverFailed)
    }
}

/// Unified flash driver backend: ops block is resolved once when the session starts.
#[derive(Copy, Clone)]
struct FlashBackend {
    target: *mut Target,
    ops: &'static FlashOps,
}

impl FlashDriver for FlashBackend {
    fn prepare(&mut self, op: FlashOperation) -> Result<(), FlashError> {
        check_driver((self.ops.prepare)(self.target, op))
    }

    fn erase_block(&mut self, addr: u32, len: usize) -> Result<(), FlashError> {
        check_driver((self.ops.erase)(self.target, addr, len))
    }

    fn write_block(&mut self, dest: u32, data: &[u8]) -> Result<(), FlashError> {
        check_driver((self.ops.write)(self.target, dest, data))
    }

    fn done(&mut self) -> Result<(), FlashError> {
        check_driver((self.ops.done)(self.target))
    }
}

struct ActiveFlash {
    manager: FlashManager<FlashBackend>,
    target: *mut Target,
}

impl ActiveFlash {
    const fn new() -> Self {
        Self {
            manager: FlashManager::new(),
            target: core::ptr::null_mut(),
        }
    }
}

/// Static state for active flash programming session.
/// Kept as a direct `FlashManager` (`new()` is all-zeros) rather than `Option<FlashManager>`
/// so the 2.3 KB buffer lives in `.bss` instead of `.data` (and avoids a 2.3 KB stack copy
/// when constructing a new session). `target` being non-null marks an active session.
static ACTIVE_FLASH: SyncCell<ActiveFlash> = SyncCell::new(ActiveFlash::new());

fn with_active_flash<R>(f: impl FnOnce(&mut ActiveFlash) -> R) -> R {
    // SAFETY: GDB target dispatch is single-threaded and flash operations do not re-enter
    // `with_active_flash`, so only one `&mut ActiveFlash` exists for the duration of `f`.
    let state = unsafe { ACTIVE_FLASH.as_mut() };
    f(state)
}

/// Convert a Rust [`FlashDesc`] into a [`FlashRegion`] using the same `writebufsize`
/// sizing rule as C `target_flash_setup_c`.
fn region_from_desc(desc: &FlashDesc) -> FlashRegion {
    let writesize = if desc.writesize == 0 {
        desc.blocksize
    } else {
        desc.writesize
    };
    let writebufsize = if writesize > 0 && writesize <= 1024 / 2 {
        writesize * (1024 / writesize)
    } else {
        writesize
    };
    let geom = FlashGeometry::new(
        desc.start,
        desc.length,
        desc.blocksize,
        writesize,
        writebufsize,
        desc.erased,
    );
    let mut extra_sizes = heapless::Vec::new();
    for &sz in desc.erasesizes {
        if sz == 0 {
            break;
        }
        let _ = extra_sizes.push(sz);
    }
    FlashRegion::new(geom, extra_sizes)
}

fn ensure_manager(state: &mut ActiveFlash, target: *mut Target) -> bool {
    if target.is_null() {
        return false;
    }
    if !state.target.is_null() {
        if state.target == target {
            return true;
        }
        // Target changed: finalize previous manager
        let _ = state.manager.complete();
        state.target = core::ptr::null_mut();
    }

    // The architecture of the target decides which registry may answer, in the same order as
    // `target::driver_for()`. The two families are not interchangeable: their `part_id`s come
    // from unrelated id spaces (an ARM DBGMCU device id vs a RISC-V chip id), so a
    // cross-architecture fallback could only ever pick a wrong driver.
    let mut map = crate::target::MemoryMap::new();
    let ops = if crate::arch::riscv::get_riscv_context(target).is_some() {
        let Some(driver) = crate::arch::riscv::driver_registry::active_driver() else {
            bmpwarning!("flash: no active RISC-V driver for target\n");
            return false;
        };
        driver.memory_map(&mut map);
        &RISCV_FLASH_OPS
    } else if crate::arch::arm::cortexm::is_cortexm(target) {
        let Some(driver) = crate::arch::arm::driver_registry::active_driver_for(target) else {
            bmpwarning!("flash: no active ARM driver for part 0x{:x}\n", unsafe {
                (*target).part_id as u32
            });
            return false;
        };
        driver.memory_map(&mut map);
        &ARM_FLASH_OPS
    } else {
        bmpwarning!("flash: target is neither RISC-V nor Cortex-M\n");
        return false;
    };

    state.manager.reset(Some(FlashBackend { target, ops }));
    for desc in map.flash_regions() {
        state.manager.add_region(region_from_desc(desc));
    }

    state.target = target;
    true
}

// ---------------------------------------------------------------------------
// Flash Operations
// ---------------------------------------------------------------------------

fn with_active_manager(
    target: *mut Target,
    op_name: &str,
    f: impl FnOnce(&mut FlashManager<FlashBackend>) -> Result<(), FlashError>,
) -> bool {
    if !set_flash_mode(target, true) {
        bmpwarning!("{}: enter_flash_mode failed\n", op_name);
        return false;
    }

    with_active_flash(|state| {
        if !ensure_manager(state, target) {
            bmpwarning!("{}: get_or_create_manager failed\n", op_name);
            return false;
        }
        f(&mut state.manager).is_ok()
    })
}

pub fn target_flash_erase(target: *mut Target, addr: u32, len: usize) -> bool {
    let ok = with_active_manager(target, "flash_erase", |mgr| mgr.erase(addr, len));
    if !ok {
        bmpwarning!("flash_erase: failed at 0x{:x} len 0x{:x}\n", addr, len);
    }
    ok
}

pub fn target_flash_write(target: *mut Target, dest: u32, src: *const u8, len: usize) -> bool {
    if src.is_null() && len > 0 {
        bmpwarning!("flash_write: src is null\n");
        return false;
    }
    let slice = unsafe { core::slice::from_raw_parts(src, len) };
    let ok = with_active_manager(target, "flash_write", |mgr| mgr.write(dest, slice));
    if !ok {
        bmpwarning!("flash_write: failed at 0x{:x}\n", dest);
    }
    ok
}

pub fn target_flash_complete(target: *mut Target) -> bool {
    if target.is_null() || unsafe { !(*target).flash_mode } {
        return false;
    }

    let result = with_active_flash(|state| {
        if state.target.is_null() {
            return true;
        }
        let ok = state.manager.complete().is_ok();
        state.manager.reset(None);
        state.target = core::ptr::null_mut();
        ok
    });

    set_flash_mode(target, false);
    result
}

/// Cleanup any active flash programming session and exit flash mode if needed.
pub fn flash_cleanup(target: *mut Target) {
    if !target.is_null() && unsafe { (*target).flash_mode } {
        set_flash_mode(target, false);
    }
    with_active_flash(|state| {
        state.manager.reset(None);
        state.target = core::ptr::null_mut();
    });
}
