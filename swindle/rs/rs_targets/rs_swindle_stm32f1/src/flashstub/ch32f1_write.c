/*
 * This file is part of the Black Magic Debug project.
 *
 * Copyright (C) 2026 1BitSquared <info@1bitsquared.com>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

/*
 * Fast-mode flash programming stub for the WCH CH32F103 (datasheet 24.4.6).
 *
 * The probe unlocks FPEC (KEYR + MODEKEYR), copies the chunk to SRAM and calls this
 * stub, so the 128-byte write buffer is fed at core speed with zero SWD traffic in flight.
 *
 * Arguments (Cortex-M AAPCS):
 *   r0 = dest (128-byte aligned flash destination)
 *   r1 = src  (word-aligned SRAM buffer)
 *   r2 = len  (byte count, multiple of 128)
 *
 * Exit code: `bkpt 1` on success, `bkpt 0` on flash error.
 */

#include <stdint.h>
#include "stub.h"

#define FPEC_BASE       0x40022000U
#define FPEC_SR         (*(volatile uint32_t *)(FPEC_BASE + 0x0CU))
#define FPEC_CR         (*(volatile uint32_t *)(FPEC_BASE + 0x10U))
#define FPEC_AR         (*(volatile uint32_t *)(FPEC_BASE + 0x14U))

#define FPEC_SR_BSY        (1U << 0U)
#define FPEC_SR_ERROR_MASK 0x14U
#define FPEC_SR_EOP        (1U << 5U)

#define FPEC_CR_STRT       (1U << 6U)
#define FPEC_CR_FTPG       (1U << 16U)
#define FPEC_CR_BUFLOAD    (1U << 18U)
#define FPEC_CR_BUFRST     (1U << 19U)

#define PAGE_SIZE          128U
#define GROUP_BYTES        16U
#define WORDS_PER_GROUP    4U

static inline __attribute__((always_inline)) void wait_not_busy(void)
{
	while (FPEC_SR & FPEC_SR_BSY)
		continue;
}

void __attribute__((naked)) __attribute__((noreturn)) ch32f1_write_stub(
	uint32_t dest, const uint32_t *src, uint32_t len)
{
	wait_not_busy();
	FPEC_CR = FPEC_CR_FTPG;

	while (len >= PAGE_SIZE) {
		FPEC_CR = FPEC_CR_FTPG | FPEC_CR_BUFRST;
		wait_not_busy();
		FPEC_SR = FPEC_SR_EOP;

		volatile uint32_t *dst = (volatile uint32_t *)dest;
		for (uint32_t group = 0; group < PAGE_SIZE / GROUP_BYTES; ++group) {
			dst[0] = src[0];
			dst[1] = src[1];
			dst[2] = src[2];
			dst[3] = src[3];
			dst += WORDS_PER_GROUP;
			src += WORDS_PER_GROUP;
			__asm__ volatile("dsb" ::: "memory");
			FPEC_CR = FPEC_CR_FTPG | FPEC_CR_BUFLOAD;
			wait_not_busy();
			FPEC_SR = FPEC_SR_EOP;
		}

		FPEC_AR = dest;
		FPEC_CR = FPEC_CR_FTPG | FPEC_CR_STRT;
		wait_not_busy();

		uint32_t sr = FPEC_SR;
		FPEC_SR = FPEC_SR_EOP;
		if (sr & FPEC_SR_ERROR_MASK) {
			FPEC_CR = 0U;
			stub_exit(0);
		}

		dest += PAGE_SIZE;
		len -= PAGE_SIZE;
	}

	FPEC_CR = 0U;
	stub_exit(1);
	for (;;)
		continue;
}

// EOF
