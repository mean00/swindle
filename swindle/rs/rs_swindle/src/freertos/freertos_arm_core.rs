//! Cortex-M Core Register Abstraction
//!
//! Provides the base structural layout and read/write semantics for handling the
//! 17 core Cortex-M registers (R0-R15 + xPSR) during context switches.

setup_log!(false);
//use crate::bmpwarning;
crate::gdb_print_init!();

use crate::bmp::{bmp_read_mem32, bmp_write_mem32};
use crate::bmp::{bmp_read_registers, bmp_write_register};
use crate::target::RegId;

const CORTEXM_GPR_REG_COUNT: usize = 17; // r00..r15+xpr = 17 reg
/// Internal cache for the 17 ARM Cortex-M general purpose registers and PSR.
pub struct freertos_cortexm_core {
    /// R0..R15 + PSR
    pub registers: [u32; CORTEXM_GPR_REG_COUNT],
    /// Internal pointer used during stack unwinding/winding
    pub pointer: u32,
}

impl freertos_cortexm_core {
    /// Creates a new zeroed out `freertos_cortexm_core`.
    ///
    /// `const` so a handler can live in a `static` instead of on the heap.
    pub const fn new() -> Self {
        freertos_cortexm_core {
            registers: [0; CORTEXM_GPR_REG_COUNT], // R0..R15 + PSR
            pointer: 0,
        }
    }

    /// Flushes the internally cached registers out to the physical hardware registers.
    pub fn write_current_gpr_registers(&self) -> bool {
        for (i, &val) in self.registers.iter().enumerate() {
            let id = if i == 16 {
                RegId::Status
            } else {
                RegId::Gpr(i as u8)
            };
            if bmp_write_register(id, val).is_err() {
                bmpwarning!(
                    "write_current_gpr_registers: failed to write register {}\n",
                    i
                );
                return false;
            }
        }
        true
    }

    /// Populates the internally cached registers directly from the physical hardware registers.
    pub fn read_current_gpr_registers(&mut self) -> bool {
        let regs = bmp_read_registers();
        if regs.len() < CORTEXM_GPR_REG_COUNT {
            bmpwarning!("Registers list too small\n");
            return false;
        }
        self.registers[..CORTEXM_GPR_REG_COUNT].copy_from_slice(&regs[..CORTEXM_GPR_REG_COUNT]);
        true
    }

    /// Retrieves the current stack pointer (R13).
    pub fn get_sp(&self) -> u32 {
        self.registers[13]
    }
    /// Write a single value to the stack, decrementing pointer first.
    /// Used for values not in the register array (e.g. EXC_RETURN, PSPLIM).
    pub fn write_ascending(&mut self, value: u32) -> bool {
        self.pointer -= 4;
        bmp_write_mem32(self.pointer, &[value])
    }

    /// Pushes a slice of the internal registers to the stack memory in ascending order.
    pub fn push_ascending(&mut self, first: usize, last: usize) -> bool {
        let to_push = last - first;
        self.pointer -= 4u32 * to_push as u32;
        bmp_write_mem32(self.pointer, &self.registers[first..last])
    }

    /// Pushes a slice of the internal registers to the stack memory in descending order.
    pub fn push_descending(&mut self, first: usize, last: usize) -> bool {
        let to_push = last - first;
        self.pointer -= 4u32 * to_push as u32;
        for reg in 0..to_push {
            let r = last - 1 - reg;
            bmp_write_mem32(
                self.pointer + 4u32 * (reg as u32),
                &self.registers[r..r + 1],
            );
        }
        true
    }

    /// Pops a slice of registers from the stack memory in ascending order.
    pub fn pop_ascending(&mut self, first: usize, last: usize) -> bool {
        let ret = bmp_read_mem32(self.pointer, &mut self.registers[first..last]);
        self.pointer += 4 * (last - first) as u32;
        ret
    }

    /// Pops a slice of registers from the stack memory in descending order.
    pub fn pop_descending(&mut self, first: usize, last: usize) -> bool {
        let to_push = last - first;
        let mut ret: bool = true;
        for reg in 0..to_push {
            let r = last - 1 - reg;
            ret &= bmp_read_mem32(
                self.pointer + 4u32 * (reg as u32),
                &mut self.registers[r..r + 1],
            );
        }
        self.pointer += 4 * (last - first) as u32;
        ret
    }

    /// Pushes the standard Cortex-M hardware exception frame:
    /// xPSR, PC, LR, R12, and R0..R3.
    pub fn push_exception_frame(&mut self) -> bool {
        self.push_ascending(16, 17) // xpsr
            && self.push_ascending(14, 16) // LR, PC
            && self.push_ascending(12, 13) // R12
            && self.push_ascending(0, 4) // R0, R1, R2, R3
    }

    /// Pops the standard Cortex-M hardware exception frame:
    /// R0..R3, R12, LR, PC, and xPSR.
    pub fn pop_exception_frame(&mut self) -> bool {
        self.pop_ascending(0, 4) // r0..r3
            && self.pop_ascending(12, 13) // R12
            && self.pop_ascending(14, 16) // LR/PC
            && self.pop_ascending(16, 17) // XPSR
    }
}
