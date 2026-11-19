//! Optional SDI (WCH CH32V0xx single-wire debug) feature seam (`SWINDLE_WITH_SDI`).

#[cfg(not(any(feature = "sdi", feature = "hosted")))]
#[path = "riscv_extra_sdi_stubs.rs"]
mod imp;
#[cfg(any(feature = "sdi", feature = "hosted"))]
#[path = "riscv_extra_sdi.rs"]
mod imp;

pub use imp::*;
