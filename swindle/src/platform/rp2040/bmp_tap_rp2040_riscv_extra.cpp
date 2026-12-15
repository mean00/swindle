/**
 * @file bmp_tap_rp2040_riscv_extra.cpp
 * @brief Pin hand-over for the WCH SDI mode (RP2040): the PIO program upload that
 *        used to sit in bmp_tap_rp2040.cpp.
 *
 * SDI is optional and is a leaf of the RISC-V support, so its side of the pin
 * mode switch lives in this file, next to the transport it configures
 * (bmp_sdiTap_rp2040_riscv_extra.cpp). Everything the rest of the firmware sees
 * is the two hooks declared in swindle/include/bmp_riscv_extra.h, which
 * bmp_tap_rp2040.cpp calls and src/template/bmp_riscv_extra_stubs.cpp replaces
 * with no-ops when SWINDLE_WITH_SDI=OFF.
 */
#include "esprit.h"
#include "lnGPIO.h"
#include "ln_rp_pio.h"
#include "bmp_pinmode.h"
#include "bmp_pinout.h"
#include "lnBMP_pins.h"
#include "lnRP2040_pio.h" /* LN_SWD_PIO_ENGINE (the shared SWD/RVSWD/SDI engine) */
#include "bmp_pio_sdi.h"
#include "bmp_riscv_extra.h"

/* The shared SWD/RVSWD/SDI state machine, owned by bmp_tap_rp2040.cpp. */
extern rpPIO_SM *xsm;

/**
 * @brief Upload and configure the single-wire SDI PIO program (WCH CH32V0xx).
 *
 * SDI is a one-wire pseudo open-drain protocol: only the shared SWDIO line is
 * used, there is no clock or direction side-set. The line idles high through
 * the pad pull-up and the PIO program pulls it low for each bit. When SDI is
 * selected after a SWD/RVSWD session the clock/direction pads are released
 * from PIO function so they do not float while the SWDIO pad stays on PIO.
 */
/* Requested SDI state-machine clock. rpPIO_SM::setSpeed() floors the divider
 * (intdiv = clk_sys / fq, see ln_rp_pio.cpp):
 *   - RP2040 (clk_sys = 125 MHz): 125 / 17.5 -> CLKDIV = 7 -> 17.857 MHz
 *     (56 ns/cycle; 4-cycle logic-1 low = 224 ns, under the 2T = 250 ns ceiling).
 *   - RP2350 (clk_sys = 150 MHz): 150 / 17.5 -> CLKDIV = 8 -> 18.750 MHz
 *     (53.33 ns/cycle; 4-cycle logic-1 low = 213 ns, 13-cycle logic-0 low = 693 ns).
 * Previously 16 MHz gave CLKDIV = 9 (16.667 MHz, 60 ns/cycle, 240 ns logic-1 low)
 * on RP2350, below the ~17-26 MHz valid band in sdi.pio. */
#define SDI_PIO_FREQUENCY_HZ 17500000U
static void setupSDI()
{
    lnPin pin_sdi = _mapping[TSWDIO_PIN];
    lnPin pin_clk = _mapping[TSWDCK_PIN];
    lnPin pin_dir = _mapping[TDIRECTION_PIN];

    xsm->reset();
    lnDigitalWrite(pin_clk, 1);
    lnPinMode(pin_clk, lnOUTPUT);

    lnPinModePIO(pin_sdi, LN_SWD_PIO_ENGINE, true); // PIO0 + pull-up (idle high)
    lnPinModePIO(pin_dir, LN_SWD_PIO_ENGINE);
    xsm->setSpeed(SDI_PIO_FREQUENCY_HZ);
    xsm->setBitOrder(false, false); // MSB-first: WCH SDI frames start at bit 31

    rpPIO_pinConfig pinConfig;
    pinConfig.sets.pinNb = 1;
    pinConfig.sets.startPin = pin_sdi;
    pinConfig.outputs.pinNb = 1;
    pinConfig.outputs.startPin = pin_sdi;
    pinConfig.inputs.pinNb = 1;
    pinConfig.inputs.startPin = pin_sdi;
    xsm->uploadCode(sizeof(sdi_program_instructions) / 2, sdi_program_instructions, sdi_wrap_target, sdi_wrap);
    xsm->configure(pinConfig);
    xsm->configureSideSet(pin_dir, 1, 1, false);

    // Pseudo open-drain baseline: output level 0 while the direction floats,
    // and level shifter DIR = 0 (target -> probe) when idle.
    // pindirs=1 + side 1 then drives a 0 (line low); pindirs=0 + side 0 floats
    // back high through the pull-up and lets the target drive the wire.
    xsm->setPinsValue(0);
    xsm->setPinDir(pin_sdi, false);
    xsm->setPinDir(pin_dir, true);
    xsm->execute();
}

/**
 * @brief Pin hand-over for the SDI mode, called by bmp_gpio_pinmode().
 *
 * The upload itself is the only thing SDI needs from the pin mode switch: the
 * program drives the single wire from the FIFO, so there is nothing to hand back
 * on the way out - the next bmp_gpio_pinmode() reprograms the pads anyway.
 */
void sdi_pinmode_enter()
{
    setupSDI();
}

/**
 * @brief Leave the SDI mode: nothing to do (the next pin mode reprograms the pads).
 */
void sdi_pinmode_leave()
{
}

// EOF
