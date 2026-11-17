//! LN probes (GD32F303 / CH32V307) — the "bluepill" family: the pin encoding the
//! two packages' tables are written with.
//!
//! The pin tables stay plain data (`ln_48pins.rs` / `ln_64pins.rs`, selected in
//! `lib.rs`) because `swindle/tools/gen_board_header` `include!`s them. The code
//! that drives the board's own signals is family independent (one implementation
//! in `../reset_pin.rs`, which takes the pin type from here), so only the encoding
//! is left in this module.

pub(crate) mod pins;

/// The `lnPin` encoding's pin type, under the name the board code drives it with.
pub(crate) use rust_esprit::Pin;

use crate::BOARD;
use crate::board_desc::DEV_NRST;

/// The target nRST line of the board this firmware was built for, as an `lnPin`.
///
/// The board table stores pins as plain numbers; `lnPin` stops at `PG15`, so a
/// number outside `0..=PG15` is a board-table bug the build should catch.
pub(crate) fn nrst_pin() -> Pin {
    const _: () = assert!(BOARD.dev[DEV_NRST] >= 0 && BOARD.dev[DEV_NRST] <= Pin::PG15 as i32);
    Pin::from(BOARD.dev[DEV_NRST] as u32)
}
