//! GDB Remote Serial Protocol (RSP) framing, XML descriptors, and main loop.

pub(crate) mod crc;
pub(crate) mod decoder;
pub mod encoder;
pub mod memory_map_xml;
pub(crate) mod packet_symbols;
pub(crate) mod swindle;
pub mod target_xml;
