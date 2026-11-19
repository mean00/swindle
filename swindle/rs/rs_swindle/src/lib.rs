//! Swindle GDB stub — a Rust-based debug probe firmware.
//!
//! This crate implements the GDB remote protocol for the Swindle debug probe.
//! It handles GDB commands (read/write registers, memory, flash, breakpoints,
//! watchpoints, stepping, etc.) and dispatches them to the underlying BMP
//! (Black Magic Probe) C library or to the RPC layer for remote probe access.
//!
//! ## Build targets
//!
//! - **Native (embedded)**: Runs directly on the probe MCU (RP2040, GD32, CH32).
//!   Uses `no_std` and accesses hardware via the BMP C library.
//! - **Hosted (desktop)**: Runs on a PC, communicating with a remote probe
//!   over TCP/IP via the RPC protocol.
//!
//! ## Module structure
//!
//! | Module | Description |
//! |--------|-------------|
//! | `bmp` | BMP C FFI bindings |
//! | `bmplogger` | Logging and GDB console output |
//! | `commands` | GDB command handlers (breakpoints, flash, memory, etc.) |
//! | `crc` | CRC32 computation |
//! | `decoder` | GDB packet decoder |
//! | `encoder` | GDB packet encoder |
//! | `freertos` | FreeRTOS task list inspection |
//! | `glue` | C/Rust glue code |
//! | `native` | Native (embedded) build modules |
//! | `hosted` | Hosted (desktop) build modules |
//! | `packet_symbols` | GDB protocol constants |
//! | `parsing_util` | Hex string parsing utilities |
//! | `rpc_common` | Shared RPC protocol definitions |
//! | `riscv_extra` | SDI (WCH single-wire) feature seam — optional, see `SWINDLE_WITH_SDI` |
//! | `rtt` | SEGGER RTT support |
//! | `settings` | Persistent key-value settings |
//! | `sw_breakpoints` | Software breakpoint management |
//! | `swindle` | Main GDB stub loop |
//! | `util` | Memory allocation utilities |

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(not(feature = "std"), no_main)]
#![allow(non_upper_case_globals)]
#![allow(non_snake_case)]
#![allow(non_camel_case_types)]
// Both are deny-by-default clippy lints that any `extern "C"` shim trips on
// purpose: the exported entry points take raw pointers handed over by C
// (src/bmp.rs), and the driver registry hands out `&'static mut` from
// `&'static self`, which is its whole point (src/target/registry.rs).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
#![allow(clippy::mut_from_ref)]
//
extern crate alloc;
#[cfg(feature = "hosted")]
extern crate std;
//#![allow(unused_imports)]
// `bmp`, `bmplogger`, `commands`, `encoder` and `parsing_util` are public
// because target driver crates declare their own `mon` commands
// (`RustRiscvTargetDriver::commands()`) in terms of `commands::{CommandTree, HelpTree}`.
pub mod bmp;
#[macro_use]
pub mod bmplogger;
pub mod commands;
mod crc;
mod decoder;
pub mod encoder;
pub mod flash;
pub use flash as flash_manager;
pub mod arm;
/// Hex formatting, the inverse direction of [`parsing_util`].
pub mod format_util;
mod freertos;
mod glue;
mod mem_cache;
mod packet_symbols;
pub mod parsing_util;
pub mod platform;
pub mod reset_pin;
pub mod riscv;
/// Exit codes the on-target flash stubs publish at their trap instruction
/// (`STUB_EXIT_OK` / `STUB_EXIT_FAIL`), shared by the ARM and RISC-V runners.
pub mod stub_exit;
pub mod target;
// The SDI (WCH CH32V0xx single-wire) support is optional and sits behind this
// The SDI (WCH CH32V0xx single-wire) support is optional and sits behind this
// seam: see swindle/include/bmp_riscv_extra.h for the C half. With the `sdi`
// cargo feature on (CMake: SWINDLE_WITH_SDI, wired in swindle/rs/CMakeLists.txt)
// riscv_extra_sdi.rs is the SDI implementation — itself split into
// riscv_extra_sdi_native.rs (the probe's C transport) and
// riscv_extra_sdi_hosted.rs (the same scan over the class-I SDI RPC), chosen by
// one `hosted` test; with the feature off the stubs in
// riscv_extra_sdi_stubs.rs answer for it, so the firmware is a plain SWD/RVSWD
// probe. A hosted build always takes the real module: its C side
// (blackmagic_addon/hosted/remote_sdi_protocol.c) always links the native leg.
#[cfg(not(any(feature = "sdi", feature = "hosted")))]
#[path = "riscv_extra_sdi_stubs.rs"]
mod riscv_extra;
#[cfg(any(feature = "sdi", feature = "hosted"))]
#[path = "riscv_extra_sdi.rs"]
mod riscv_extra;
// Sizes of the two arena regions.  Shared by both halves of the seam: the
// implementation allocates them, `mon arena` reports them, and the probe's RAM
// budget (SWINDLE_SESSION_ARENA_RAM_KIB) has to allow for them.
mod session_arena_size;
// The session arena (see malloc_used.md) is optional in the same way: with
// `session_arena` on (CMake: SWINDLE_SESSION_ARENA, wired in
// swindle/rs/CMakeLists.txt) session_arena.rs serves the session allocations
// from two `.bss` regions; with it off session_arena_stubs.rs forwards to the
// heap, so the C side — which session_arena_shim.h redirects
// calloc/malloc/free to the swindle_session_* names — links and behaves
// exactly as before.
mod rtt_consts;
#[cfg(not(feature = "session_arena"))]
#[path = "session_arena_stubs.rs"]
mod session_arena;
#[cfg(feature = "session_arena")]
#[path = "session_arena.rs"]
mod session_arena;
mod setting_keys;
mod settings;
mod sync_cell;
pub use sync_cell::SyncCell;
pub mod rpc_common;
pub mod rpc_common_generated;
/// Framing, escaping and the CBOR payload shared by both RPC halves.
pub mod rpc_wire;
// Feature-gated modules: native vs hosted
#[cfg(feature = "hosted")]
pub mod hosted;
#[cfg(not(feature = "hosted"))]
pub mod native;
// RPC modules: hosted vs target
cfg_if::cfg_if! {
    if #[cfg(feature = "hosted")] {
        pub use hosted::{rpc_host, rpc_host_generated};
    } else {
        pub use native::{rpc_target, rpc_target_generated, rpc_target_impl};
    }
}
// rtt and sw_breakpoints are at crate root (contents are #[cfg] guarded)
#[cfg(not(feature = "hosted"))]
mod bmp_bridge_stubs;
/// The two C ABI stubs the old `c_interface/bmp_stubs_c.cpp` held (same symbols,
/// `xAssert(0)` behaviour preserved). Built in both halves, like the C file was.
mod bmp_stubs;
pub mod memory_map_xml;
mod rtt;
mod sw_breakpoints;
pub mod target_xml;
// USB vs network vs hosted transport
cfg_if::cfg_if! {
    if #[cfg(not(any(feature = "hosted", feature = "network")))] {
        mod usb;
    } else {
        mod not_usb;
    }
}
#[cfg(feature = "network")]
pub mod net;
mod util;
//
mod swindle;
pub(crate) use swindle::{rngdb_output_flush, rngdb_send_data, rngdb_send_data_u8};
//
crate::gdb_print_init!();
//
// EOF
