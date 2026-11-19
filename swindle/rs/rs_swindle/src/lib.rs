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
pub mod arch;
pub mod commands;
pub mod flash;
pub use flash as flash_manager;
/// Hex formatting, the inverse direction of [`parsing_util`].
pub mod format_util;
mod freertos;
pub mod gdb;
pub(crate) use gdb::swindle::{rngdb_output_flush, rngdb_send_data, rngdb_send_data_u8};
pub(crate) use gdb::{crc, decoder, packet_symbols};
pub use gdb::{encoder, memory_map_xml, target_xml};
mod arena;
mod glue;
mod mem_cache;
pub mod parsing_util;
pub mod platform;
pub mod reset_pin;
mod rtt;
/// Exit codes the on-target flash stubs publish at their trap instruction
/// (`STUB_EXIT_OK` / `STUB_EXIT_FAIL`), shared by the ARM and RISC-V runners.
pub mod stub_exit;
pub mod target;
pub(crate) use rtt::consts as rtt_consts;
mod sdi;
pub(crate) use sdi as riscv_extra;
mod settings;
pub(crate) use settings::keys as setting_keys;
mod sync_cell;
pub use sync_cell::SyncCell;
pub mod rpc;
#[cfg(feature = "hosted")]
pub use rpc::hosted;
#[cfg(not(feature = "hosted"))]
pub use rpc::native;
pub use rpc::{rpc_common, rpc_common_generated, rpc_wire};
cfg_if::cfg_if! {
    if #[cfg(feature = "hosted")] {
        pub use rpc::hosted::{rpc_host, rpc_host_generated};
    } else {
        pub use rpc::native::{rpc_target, rpc_target_generated, rpc_target_impl};
    }
}
// rtt and sw_breakpoints are at crate root (contents are #[cfg] guarded)
#[cfg(not(feature = "hosted"))]
mod bmp_bridge_stubs;
/// The two C ABI stubs the old `c_interface/bmp_stubs_c.cpp` held (same symbols,
/// `xAssert(0)` behaviour preserved). Built in both halves, like the C file was.
mod bmp_stubs;
mod sw_breakpoints;
// USB vs network vs hosted transport
pub mod transport;
//
crate::gdb_print_init!();
//
// EOF
