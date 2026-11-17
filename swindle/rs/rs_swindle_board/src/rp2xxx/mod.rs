//! RP2040 / RP2350 probes: the pin encoding the RP board's table is written with.
//!
//! The pin table (`rp_carrier.rs`, selected in `lib.rs`) matches
//! `swindle/src/platform/rp2040/bmp_pinout_rp2040.h`. The nRST line is driven by
//! `../reset_pin.rs`, which takes the RP pin type from here.

pub(crate) mod pins;

/// The RP2xxx pin type, under the name the board code drives it with.
pub(crate) use rust_esprit::gpio_rp2xxx::Pin;

use crate::BOARD;
use crate::board_desc::DEV_NRST;

/// The target nRST line of the board this firmware was built for, as an RP pad.
///
/// The board table stores pins as plain numbers, so the mapping to a [`Pin`] is
/// checked: a number that names no pad (negative, or past `GPIO29` — the last one
/// on both the RP2040 and the RP2350) fails the build here instead of building an
/// invalid `#[repr(i32)]` enum.
pub(crate) fn nrst_pin() -> Pin {
    const NRST_PIN: Pin = match Pin::from_number(BOARD.dev[DEV_NRST] as u32) {
        Some(pin) => pin,
        None => panic!("BOARD.dev[DEV_NRST] is not a real RP2xxx pad"),
    };
    NRST_PIN
}
