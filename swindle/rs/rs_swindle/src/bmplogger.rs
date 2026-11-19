#![allow(dead_code)]
use core::convert::Infallible;
use ufmt::uWrite;

//---------------------------------
//
//---------------------------------

use crate::format_util::{
    HEX_BUFFER_SIZE, HexCase, MAX_HEX_DIGITS, hex_digits, hex_padded, hex_width,
};
use ufmt::uwrite;
pub struct G;

impl uWrite for G {
    type Error = Infallible;

    fn write_str(&mut self, s: &str) -> Result<(), Infallible> {
        crate::glue::gdb_out_rs(s);
        Ok(())
    }
}
impl G {
    #[inline(never)]
    pub fn print_str(s: &str) {
        crate::glue::gdb_out_rs(s);
    }

    #[inline(never)]
    pub fn print_int(val: i64) {
        let _ = uwrite!(&mut G, "{}", val);
    }
    /// Print `0x` and `value` in lower-case hex without leading zeros (C `%x`).
    #[inline(never)]
    pub fn print_hex(value: u32) {
        Self::print_hex_padded(value, hex_width(value), HexCase::Lower);
    }

    /// Print `value` as exactly `digits` hex digits, without a `0x` prefix.
    #[inline(never)]
    pub fn print_hex_digits(value: u32, digits: usize, case: HexCase) {
        let mut buf = [0u8; MAX_HEX_DIGITS];
        Self::print_str(hex_digits(value, digits, case, &mut buf));
    }

    /// Print `0x` and `value` as exactly `digits` hex digits (C `%08x` / `%08X`).
    ///
    /// The prefix and the digits go out in one write: see [`hex_padded`].
    #[inline(never)]
    pub fn print_hex_padded(value: u32, digits: usize, case: HexCase) {
        let mut buf = [0u8; HEX_BUFFER_SIZE];
        Self::print_str(hex_padded(value, digits, case, &mut buf));
    }
}
pub struct Hex<T>(pub T);
pub trait ToLog {
    fn log(self);
}

// Handle strings and double references (from iterators)
impl ToLog for &str {
    #[inline(always)]
    fn log(self) {
        G::print_str(self);
    }
}
impl ToLog for &&str {
    #[inline(always)]
    fn log(self) {
        G::print_str(self);
    }
}
impl<const N: usize> ToLog for heapless::String<N> {
    #[inline(always)]
    fn log(self) {
        G::print_str(self.as_str());
    }
}
impl<const N: usize> ToLog for &heapless::String<N> {
    #[inline(always)]
    fn log(self) {
        G::print_str(self.as_str());
    }
}
// Handle characters
impl ToLog for char {
    #[inline(always)]
    fn log(self) {
        let mut buf = [0u8; 4];
        G::print_str(self.encode_utf8(&mut buf));
    }
}
// Handle Booleans
impl ToLog for bool {
    #[inline(always)]
    fn log(self) {
        G::print_str(if self { "true" } else { "false" });
    }
}

// Handle all integer types
impl ToLog for i32 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for u32 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for i16 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for u16 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for i8 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for u8 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for i64 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self);
    }
}
impl ToLog for u64 {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}
impl ToLog for usize {
    #[inline(always)]
    fn log(self) {
        G::print_int(self as i64);
    }
}

// ── bmplog! / bmpwarning! / setup_log! macros ──
//
// bmplog! is a compile-time toggle: setup_log!(true) makes it active,
// setup_log!(false) makes it a no-op (zero cost).
// bmpwarning! is always active (no guard).

#[macro_export]
macro_rules! bmplog {
    ($($args:tt)*) => {
        if bmplog_enabled!() {
            $crate::logger!($($args)*);
        }
    };
}

/// bmpwarning! — always active, no guard.
/// Routes through logger! (which goes to rust_esprit::logger! on native,
/// or std::print! on hosted) — NOT through gdb_print!, to avoid corrupting
/// the GDB protocol stream.
#[macro_export]
macro_rules! bmpwarning {
    ($x:expr) => {{
        $crate::logger!($x)
    }};
    ($x:expr, $($y:expr),+) => {{
        $crate::logger!($x, $($y),+)
    }};
}

/// setup_log! — compile-time toggle for bmplog! in the calling file.
///
/// When called with `true`, bmplog! will be active (calls logger!).
/// When called with `false`, bmplog! will be a complete no-op (zero cost).
#[macro_export]
macro_rules! setup_log {
    (true) => {
        $crate::logger_init!();
        #[allow(unused_macros)]
        macro_rules! bmplog_enabled {
            () => {
                true
            };
        }
    };
    (false) => {
        $crate::logger_init!();
        #[allow(unused_macros)]
        macro_rules! bmplog_enabled {
            () => {
                false
            };
        }
    };
}

#[macro_export]
macro_rules! gdb_print2 {
    // --- Recursive Thin Branches ---

    // Case: Literal + Hex Wrapper
    ($label:literal, $crate::bmplogger::Hex($val:expr), $($rest:tt)*) => {
        {
            $crate::bmplogger::G::print_str($label);
            $crate::bmplogger::G::print_hex($val as u32);
            $crate::gdb_print!($($rest)*);
        }
    };

    // Case: Literal + Normal Value
    ($label:literal, $val:expr, $($rest:tt)*) => {
        {
            $crate::bmplogger::G::print_str($label);
            $crate::bmplogger::ToLog::log($val);
            $crate::gdb_print!($($rest)*);
        }
    };

    // Case: Two values side-by-side
    ($v1:expr, $($rest:tt)+) => {
        {
            $crate::bmplogger::ToLog::log($v1);
            $crate::gdb_print!($($rest)+);
        }
    };

    // --- Termination Base Cases ---
    ($crate::bmplogger::Hex($val:expr)) => { $crate::bmplogger::G::print_hex($val as u32); };
    ($label:literal) => { $crate::bmplogger::G::print_str($label); };
    ($val:expr)    => { $crate::bmplogger::ToLog::log($val); };

    // --- Fallback (FAT) ---
    ($x:expr, $($y:expr),+) => {
        {
            // core::compile_error!("Fat log detected!");
            #[allow(unused)]
            use ufmt::uWrite;
            let _ = ufmt::uwrite!(&mut $crate::bmplogger::G, $x, $($y),+);
        }
    };

}
#[macro_export]
macro_rules! gdb_print {
    // --- 1. RECURSIVE HEX MATCHES (Highest Priority) ---
    // We match the pattern "Hex(expr)" explicitly before general expressions.
    ($label:literal, Hex($val:expr), $($rest:tt)+) => {
        {
            $crate::bmplogger::G::print_str($label);
            $crate::bmplogger::G::print_hex($val as u32);
            $crate::gdb_print!($($rest)+);
        }
    };

    // --- 2. RECURSIVE GENERAL MATCHES ---
    ($label:literal, $val:expr, $($rest:tt)+) => {
        {
            $crate::bmplogger::G::print_str($label);
            $crate::bmplogger::ToLog::log($val);
            $crate::gdb_print!($($rest)+);
        }
    };

    ($val:expr, $($rest:tt)+) => {
        {
            $crate::bmplogger::ToLog::log($val);
            $crate::gdb_print!($($rest)+);
        }
    };

    // --- 3. TERMINATION BASE CASES ---
    // Look for Hex first!
    (Hex($val:expr)) => {{
        $crate::bmplogger::G::print_hex($val as u32);
    }};

    ($label:literal) => {{
        $crate::bmplogger::G::print_str($label);
    }};

    // This is line 269 in your error log. It must stay at the bottom
    // of the termination cases so it doesn't "steal" the Hex match.
    ($val:expr) => {{
        $crate::bmplogger::ToLog::log($val);
    }};

    // --- 4. FALLBACK ---
    ($x:expr, $($y:expr),+) => {
        {
            // core::compile_error!("Fat log detected!");
            #[allow(unused)]
            use ufmt::uWrite;
            let _ = ufmt::uwrite!(&mut $crate::bmplogger::G, $x, $($y),+);
        }
    };
}
#[macro_export]
macro_rules! gdb_println {
    ($label:literal) => {{
        $crate::bmplogger::G::print_str(core::concat!($label, "\n"));
    }};
    ($label:literal, Hex($val:expr)) => {{
        $crate::bmplogger::G::print_str($label);
        $crate::bmplogger::G::print_hex($val as u32);
        $crate::bmplogger::G::print_str("\n");
    }};
    ($label:literal, Hex($val:expr), $suffix:literal) => {{
        $crate::bmplogger::G::print_str($label);
        $crate::bmplogger::G::print_hex($val as u32);
        $crate::bmplogger::G::print_str(core::concat!($suffix, "\n"));
    }};
    ($label:literal, $val:expr, $suffix:literal) => {{
        $crate::bmplogger::G::print_str($label);
        $crate::bmplogger::ToLog::log($val);
        $crate::bmplogger::G::print_str(core::concat!($suffix, "\n"));
    }};
    ($($arg:tt)*) => {
        {
            $crate::gdb_print!($($arg)*);
            $crate::bmplogger::G::print_str("\n");
        }
    };
}
#[macro_export]
macro_rules! gdb_print_init {
    () => {
        #[cfg(feature = "hosted")]
        #[allow(unused)]
        use ufmt::uwrite;
        #[allow(unused)]
        use $crate::bmplogger::G;
        #[allow(unused_macros)]
        #[allow(unused)]
        use $crate::bmplogger::Hex;
        #[allow(unused)]
        use $crate::bmplogger::ToLog;
    };
}
