//! Session arena allocator (`.bss` pool when `session_arena` is enabled, heap stubs otherwise).

mod size;

#[cfg(not(feature = "session_arena"))]
#[path = "stubs.rs"]
mod imp;
#[cfg(feature = "session_arena")]
#[path = "arena.rs"]
mod imp;

pub use imp::*;
