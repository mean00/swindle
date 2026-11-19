//! GDB target execution control commands (`c`, `s`, `k`, `R`, `vCont`).
//!
//! Implements the GDB remote protocol execution control commands:
//!
//! - `c` — continue execution
//! - `s` — single-step
//! - `k` — kill (reset target)
//! - `R` — restart target
//! - `vCont` — extended continue/step/stop
//! - `vCont?` — query supported vCont actions
//!
//! Also provides the polling infrastructure (`rngdbstub_poll`) that is
//! called periodically to check if the target has halted and send the
//! appropriate stop reply packet.

use core::sync::atomic::{AtomicBool, Ordering};

use crate::bmp;
use crate::commands::mon::get_enable_reset;
use crate::encoder::encoder;
use crate::freertos::freertos_invalidate_cache;
use numtoa::NumToA;

static running: AtomicBool = AtomicBool::new(false);

setup_log!(false);
crate::gdb_print_init!();

//use crate::gdb_print;

/// Target halt state returned by `bmp_poll()`.
#[derive(PartialEq, Eq)]
pub enum HaltState {
    Running,
    Error,
    Request,
    Stepping,
    Breakpoint,
    Watchpoint(u32),
    Fault,
}
/// Set the running state and invalidate FreeRTOS TCB cache.
fn set_running(r: bool) {
    // Invalidate FreeRTOS TCB cache whenever target state changes
    // (resume or halt from poll), so next thread query re-scans.
    freertos_invalidate_cache();
    if r {
        // Target is about to execute: the read-ahead memory cache is stale.
        crate::mem_cache::invalidate();
    }
    running.store(r, Ordering::Relaxed);
}
/// Halt the target and send a stop reply (`T02` = SIGINT).
pub fn target_halt() {
    set_running(false);
    bmp::bmp_target_halt();
    reply_2("T", 2);
}

/// Check if the target is currently running.
pub fn target_is_running() -> bool {
    running.load(Ordering::Relaxed)
}

/// Announce the stop at the program entry point that follows a target reset.
///
/// Used by `vRun` when GDB starts a program: upstream blackmagic resets the
/// target and then reports the resulting stop with `T05` (see `exec_v_run()`
/// in `src/gdb_main.c`), so GDB learns that the program counter sits on the
/// entry point and that the target is stopped -- which is what lets it insert
/// its breakpoints before resuming.
pub fn report_reset_stop() {
    set_running(false);
    reply_2("T", 5);
}

//
fn reply_2(prefix: &str, num: u32) {
    let mut buffer: [u8; 20] = [0; 20];
    let mut e = encoder::new();
    e.begin();
    e.add(prefix);
    if num < 16 {
        e.add("0");
    }
    e.add(num.numtoa_str(16, &mut buffer));
    e.end();
}
//
fn reply_wp(prefix: &str, num: u32, prefix2: &str, num2: u32) {
    let mut buffer: [u8; 20] = [0; 20];
    let mut e = encoder::new();
    e.begin();
    e.add(prefix);
    if num < 16 {
        e.add("0");
    }
    e.add(num.numtoa_str(16, &mut buffer));
    e.add(prefix2);
    if num2 < 16 {
        e.add("0");
    }
    e.add(num2.numtoa_str(16, &mut buffer));
    e.add(";");
    e.end();
}

/// Periodic poll callback — checks if target has halted.
///
/// Called from the main loop. If the target was running and has now
/// halted, sends the appropriate stop reply packet to GDB.
#[unsafe(no_mangle)]
extern "C" fn rngdbstub_poll() {
    // this is called regularily
    let check: bool = bmp::bmp_attached() && target_is_running();
    if check {
        match bmp::bmp_poll() {
            HaltState::Running => return,           // nothing to do !
            HaltState::Error => reply_2("X", 29),   // SIGLOST
            HaltState::Stepping => reply_2("T", 5), // SIGTRAP
            HaltState::Request => reply_2("T", 2),  // SIGINT
            HaltState::Watchpoint(wp) => reply_wp("T", 5, "watch:", wp), // SIGTRAP
            HaltState::Fault => reply_2("T", 11),   // SIGSEGV
            HaltState::Breakpoint => reply_2("T", 5), // SIGTRAP
                                                     //          _ => panic!("unsupported halt state"),
        }
        set_running(false);
    }
}

//
/// Handle `R` — restart (reset) the target.
pub fn _R(_command: &str, _args: &[&str]) -> bool {
    crate::mem_cache::invalidate();
    encoder::reply_bool(bmp::bmp_reset_target());
    true
}
/// Handle `k` — kill (reset the target, or just reply OK if reset disabled).
pub fn _k(_command: &str, _args: &[&str]) -> bool {
    if get_enable_reset() != 0 {
        crate::mem_cache::invalidate();
        encoder::reply_bool(bmp::bmp_reset_target());
    } else {
        gdb_print!("reset disabled by mon enablereset\n");
        encoder::reply_ok();
    }
    true
}
//vCont[;action[:thread-id]]…’
//
/// Handle `c` — continue execution.
pub fn _c(_command: &str, args: &[&str]) -> bool {
    _vCont("vCont", args)
}
/// Handle `s` — single-step.
pub fn _s(_command: &str, args: &[&str]) -> bool {
    _vCont("vCont;s", args)
}

//#[unsafe(no_mangle)]
/// Handle `vCont` — extended continue/step/stop.
///
/// Supports:
/// - `vCont?` — query supported actions
/// - `vCont;c` — continue
/// - `vCont;s` — single-step
/// - `vCont;t` — stop (not yet implemented)
pub fn _vCont(command: &str, args: &[&str]) -> bool {
    if command.starts_with("vCont?") {
        let mut e = encoder::new();
        e.begin();
        e.add("vCont;c;s;t");
        e.end();
        return true;
    }
    if args.is_empty()
    // naked vcond
    {
        set_running(true);
        bmp::bmp_halt_resume(false);
        //encoder::reply_ok();
        return true;
    }
    let last: &str = args[0];
    if last.is_empty() {
        return false;
    }
    // vCont[;action[:thread-id]]…’
    let cmd = last.as_bytes()[0];
    match cmd {
        b'c' => {
            set_running(true);
            bmp::bmp_halt_resume(false);
            true
        }
        b's' | b'S' => {
            // also catch vCont;S0b:1;c
            set_running(true);
            bmp::bmp_halt_resume(true);
            true
        }
        b't' => {
            encoder::reply_e01(); // !! TODO !!
            true
        }
        _ => false,
    }
}
