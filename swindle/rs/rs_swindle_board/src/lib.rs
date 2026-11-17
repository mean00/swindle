#![no_std]
#![allow(non_camel_case_types, non_snake_case)]

//! Probe board wiring — the single source of truth for the probe's pinout, ADC
//! sense input, UART / USB assignation and LEDs.
//!
//! One file per board, under its family (`ln/ln_48pins.rs`, `ln/ln_64pins.rs`,
//! `rp2xxx/rp_carrier.rs`), selected by
//! `swindle/board.cmake` from the CMake options and enabled here as a feature
//! (`swindle/rs/CMakeLists.txt`). The C side does not carry a second copy of these
//! numbers: the selected file is rendered as `bmp_pinout_board.h` by
//! `swindle/tools/gen_board_header`, so `_mapping[]`, `PIN_ADC_NRESET_*` and the
//! `LN_*_INSTANCE` defines the C code sees are all generated from this table.
//!
//! Adding a board: write the file in its family directory, add its feature to
//! `Cargo.toml`, and map a CMake option set to it in `swindle/board.cmake` (plus the
//! matching pass-through feature in `rs_swindle` / `rs_swindle_leds` when they need it).

pub mod board_desc;

#[cfg(feature = "ln48")]
#[path = "bluepill/ln_48pins.rs"]
mod board;

#[cfg(feature = "ln64")]
#[path = "bluepill/ln_64pins.rs"]
mod board;

#[cfg(feature = "rp_carrier")]
#[path = "rp2xxx/rp_carrier.rs"]
mod board;

#[cfg(not(any(
    feature = "ln48",
    feature = "ln64",
    feature = "rp_carrier"
)))]
compile_error!(
    "exactly one board feature must be enabled (ln48, ln64, rp_carrier) — see swindle/board.cmake"
);

/// The LN probes' (GD32F303 / CH32V307) pin encoding.
#[cfg(any(feature = "ln48", feature = "ln64"))]
mod bluepill;

/// The RP2040 / RP2350 pin encoding.
#[cfg(feature = "rp_carrier")]
mod rp2xxx;

/// The pin encoding of the selected family, under one name: a board file writes
/// `crate::pins::pa(3)` (bluepill) or `crate::pins::gpio(11)` (RP) and compiles
/// the same way in the crate and in `swindle/tools/gen_board_header`, which
/// supplies this module from `SWINDLE_BOARD_PINS_RS`.
#[cfg(any(feature = "ln48", feature = "ln64"))]
pub(crate) use bluepill::pins;
#[cfg(feature = "rp_carrier")]
pub(crate) use rp2xxx::pins;

/// The board table's nRST number as the selected family's pin, and that pin type:
/// the same `cfg` that picked the board file above, so the pin type and the table
/// cannot disagree. This is what `reset_pin` drives.
#[cfg(any(feature = "ln48", feature = "ln64"))]
pub(crate) use bluepill::{Pin, nrst_pin};
#[cfg(feature = "rp_carrier")]
pub(crate) use rp2xxx::{Pin, nrst_pin};

/// How the selected board drives its target nRST line: one implementation, with
/// the per-family pin type / pin-number mapping at the top of the file.
#[cfg(any(feature = "ln48", feature = "ln64", feature = "rp_carrier"))]
pub mod reset_pin;

pub use board::BOARD;

/// Pin the target voltage is sensed on, in the family's pin encoding.
///
/// `0` means the selected board does not sense it (the `#ifdef
/// PIN_ADC_NRESET_DIV_BY_TWO` / `return 0` of the C++ `bridge.cpp`, and what
/// `bmp_pinout_board.h` renders as `PIN_ADC_NRESET`).
pub fn adc_nreset_pin() -> u32 {
    BOARD.adc_nreset.unwrap_or(0) as u32
}

/// Scale applied to that measurement (`PIN_ADC_NRESET_MULTIPLIER`: 2.0 when the
/// board divides the sense input by two).
pub fn adc_nreset_multiplier() -> f32 {
    BOARD.adc_multiplier
}
