//! Idiomatic Rust Flash Subsystem with C-ABI Translation Layer.

pub mod buffer;
pub mod driver;
pub mod engine;
pub mod flashstub;
pub mod geometry;
pub mod manager;

pub use buffer::{FlashSectorBuffer, MAX_FLASH_BUFFER_SIZE};
pub use driver::{FlashDriver, FlashError, FlashOperation};
pub use engine::*;
pub use flashstub::{StubCaps, StubState};
pub use geometry::FlashGeometry;
pub use manager::{FlashManager, FlashRegion};
