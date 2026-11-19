/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2022 1BitSquared <info@1bitsquared.com>
 * Written by Rafael Silva <perigoso@riseup.net>
 *
 * Rust conversion of blackmagic/src/target/target_flash.c, made for the Swindle
 * firmware. This file is a translation of that C source into Rust and stays
 * under the same license as the original Black Magic code reproduced below.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions are met:
 *
 * 1. Redistributions of source code must retain the above copyright notice, this
 *    list of conditions and the following disclaimer.
 *
 * 2. Redistributions in binary form must reproduce the above copyright notice,
 *    this list of conditions and the following disclaimer in the documentation
 *    and/or other materials provided with the distribution.
 *
 * 3. Neither the name of the copyright holder nor the names of its
 *    contributors may be used to endorse or promote products derived from
 *    this software without specific prior written permission.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 * DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
 * FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 * DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
 * SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 * CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
 * OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
 * OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
 */

//! High-level FlashManager orchestrating erase, buffered writes, and completion.

use super::buffer::FlashSectorBuffer;
use super::driver::{FlashDriver, FlashError, FlashOperation};
use super::geometry::FlashGeometry;

/// Maximum number of flash memory regions a single target can register.
pub const MAX_FLASH_REGIONS: usize = 4;

/// Maximum number of extra erase block sizes per flash region.
pub const MAX_EXTRA_ERASE_SIZES: usize = 8;

/// A registered flash region pairing geometry with its erase sizes and active operation.
pub struct FlashRegion {
    pub geometry: FlashGeometry,
    pub extra_erase_sizes: heapless::Vec<usize, MAX_EXTRA_ERASE_SIZES>,
    pub current_operation: FlashOperation,
}

impl FlashRegion {
    pub fn new(
        geometry: FlashGeometry,
        extra_erase_sizes: heapless::Vec<usize, MAX_EXTRA_ERASE_SIZES>,
    ) -> Self {
        Self {
            geometry,
            extra_erase_sizes,
            current_operation: FlashOperation::None,
        }
    }

    /// Sets the driver state to the desired operation, calling `done()` first if needed.
    pub fn set_operation(
        &mut self,
        driver: &mut impl FlashDriver,
        op: FlashOperation,
    ) -> Result<(), FlashError> {
        if self.current_operation == op {
            return Ok(());
        }

        if self.current_operation != FlashOperation::None {
            driver.done()?;
            self.current_operation = FlashOperation::None;
        }

        if op != FlashOperation::None {
            driver.prepare(op)?;
            self.current_operation = op;
        }
        Ok(())
    }
}

/// Orchestrates flash operations across one or more flash memory regions.
/// Uses zero heap allocations for bookkeeping (`heapless::Vec` for regions and erase sizes).
pub struct FlashManager<D: FlashDriver> {
    pub regions: heapless::Vec<FlashRegion, MAX_FLASH_REGIONS>,
    pub active_idx: Option<usize>,
    pub buffer: FlashSectorBuffer,
    pub backend: Option<D>,
}

impl<D: FlashDriver> Default for FlashManager<D> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D: FlashDriver> FlashManager<D> {
    pub const fn new() -> Self {
        Self {
            regions: heapless::Vec::new(),
            active_idx: None,
            buffer: FlashSectorBuffer::new(),
            backend: None,
        }
    }

    pub fn add_region(&mut self, region: FlashRegion) {
        let _ = self.regions.push(region);
    }

    pub fn reset(&mut self, backend: Option<D>) {
        self.regions.clear();
        self.active_idx = None;
        self.buffer.clear();
        self.backend = backend;
    }

    pub fn find_region_idx(&self, addr: u32) -> Option<usize> {
        self.regions.iter().position(|r| r.geometry.contains(addr))
    }

    /// Flushes any dirty data in the sector buffer to the currently active region.
    pub fn flush_active(&mut self) -> Result<(), FlashError> {
        if let Some(idx) = self.active_idx {
            let driver = self.backend.as_mut().ok_or(FlashError::NoActiveFlash)?;
            let region = &self.regions[idx];
            if self.buffer.is_dirty() {
                self.buffer.flush(&region.geometry, driver)?;
            }
        }
        Ok(())
    }

    /// Flushes any dirty data in the buffer and transitions the active region driver back to idle.
    pub fn finish_active(&mut self) -> Result<(), FlashError> {
        let mut res = Ok(());
        if let Some(idx) = self.active_idx {
            let region = &mut self.regions[idx];
            if let Some(driver) = self.backend.as_mut() {
                if self.buffer.is_dirty()
                    && let Err(e) = self.buffer.flush(&region.geometry, driver)
                {
                    res = Err(e);
                }
                if region.current_operation != FlashOperation::None {
                    if let Err(e) = driver.done()
                        && res.is_ok()
                    {
                        res = Err(e);
                    }
                    region.current_operation = FlashOperation::None;
                }
            } else {
                region.current_operation = FlashOperation::None;
                res = Err(FlashError::NoActiveFlash);
            }
            self.buffer.clear();
            self.active_idx = None;
        }
        res
    }

    /// Erases a range across flash regions.
    pub fn erase(&mut self, mut addr: u32, mut len: usize) -> Result<(), FlashError> {
        if len == 0 {
            return Ok(());
        }

        let initial_idx = self
            .find_region_idx(addr)
            .ok_or(FlashError::AddressOutOfBounds)?;
        // Anything still sitting in the write buffer belongs to the *previous* operation: flush it
        // while the region is still prepared for writes, before `set_operation(Erase)` releases the
        // driver (the sector buffer no longer prepares the driver on its own).
        self.flush_active()?;
        if self.active_idx != Some(initial_idx) {
            self.finish_active()?;
            self.active_idx = Some(initial_idx);
        }

        while len > 0 {
            let region_idx = self
                .find_region_idx(addr)
                .ok_or(FlashError::AddressOutOfBounds)?;

            if Some(region_idx) != self.active_idx {
                self.finish_active()?;
                self.active_idx = Some(region_idx);
            }

            let driver = self.backend.as_mut().ok_or(FlashError::NoActiveFlash)?;
            let region = &mut self.regions[region_idx];
            let local_start = region.geometry.align_block_down(addr);
            let best_size = region
                .geometry
                .best_erase_block(addr, len, &region.extra_erase_sizes);
            let local_end = local_start + best_size as u32;

            region.set_operation(driver, FlashOperation::Erase)?;
            driver.erase_block(local_start, best_size)?;

            let advance = core::cmp::min((local_end - addr) as usize, len);
            len -= advance;
            addr = local_end;
        }

        self.finish_active()
    }

    /// Writes data buffer into flash, chunking across regions if needed.
    pub fn write(&mut self, mut dest: u32, mut data: &[u8]) -> Result<(), FlashError> {
        if data.is_empty() {
            return Ok(());
        }

        let target_idx = self
            .find_region_idx(dest)
            .ok_or(FlashError::AddressOutOfBounds)?;

        // If crossing region boundary, flush previous region
        if self.active_idx != Some(target_idx) {
            self.finish_active()?;
            self.active_idx = Some(target_idx);
        }

        while !data.is_empty() {
            let region_idx = self
                .find_region_idx(dest)
                .ok_or(FlashError::AddressOutOfBounds)?;

            if Some(region_idx) != self.active_idx {
                self.finish_active()?;
                self.active_idx = Some(region_idx);
            }

            let driver = self.backend.as_mut().ok_or(FlashError::NoActiveFlash)?;
            let region = &mut self.regions[region_idx];
            let chunk_end = core::cmp::min(dest + data.len() as u32, region.geometry.end());
            let chunk_len = (chunk_end - dest) as usize;

            region.set_operation(driver, FlashOperation::Write)?;
            self.buffer
                .write(&region.geometry, driver, dest, &data[..chunk_len])?;

            dest = chunk_end;
            data = &data[chunk_len..];
        }

        Ok(())
    }

    /// Finalizes all regions: flushes dirty sector buffers and sets drivers to idle.
    pub fn complete(&mut self) -> Result<(), FlashError> {
        let mut first_err = self.finish_active();
        if let Some(driver) = self.backend.as_mut() {
            for region in &mut self.regions {
                if region.current_operation != FlashOperation::None {
                    if let Err(e) = driver.done()
                        && first_err.is_ok()
                    {
                        first_err = Err(e);
                    }
                    region.current_operation = FlashOperation::None;
                }
            }
        }
        first_err
    }

    /// Performs mass erase on all registered regions.
    pub fn mass_erase_all<P: FnMut()>(&mut self, mut progress_cb: P) -> Result<(), FlashError> {
        self.finish_active()?;
        let driver = self.backend.as_mut().ok_or(FlashError::NoActiveFlash)?;
        for region in &mut self.regions {
            let has_mass = driver.has_mass_erase();
            let op = if has_mass {
                FlashOperation::MassErase
            } else {
                FlashOperation::Erase
            };
            region.set_operation(driver, op)?;

            if has_mass {
                driver.mass_erase()?;
                progress_cb();
            } else {
                let block = region.geometry.block_size as u32;
                let mut addr = region.geometry.start;
                let end = region.geometry.end();
                while addr < end {
                    driver.erase_block(addr, region.geometry.block_size)?;
                    progress_cb();
                    addr = addr.wrapping_add(block);
                }
            }
            region.set_operation(driver, FlashOperation::None)?;
        }
        Ok(())
    }
}
