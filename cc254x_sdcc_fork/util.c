#include "cc254x_types.h"
#include "cc254x_map.h"
#include "util.h"

void init_clock()
{
    // TI dongle: 32 MHz crystal, internal 32 kHz RC oscillator.
    CLKCON = 0x80;
    while (CLKCONSTA != 0x80) {}

    // Enable pre-fetching of instructions from flash,
    // which makes the code execute much faster.
    MEMCTR = 0;
}

void delay_ms(uint16 milliseconds)
{
    // TODO: make this more accurate.
    // A great way would be to use the compare feature of Timer 4 and then
    // wait for the right number of compare events to happen, but then we
    // can't use that channel for PWM in the future.
    while(milliseconds--)
    {
        delay_us(250);
        delay_us(250);
        delay_us(250);
        delay_us(249); // there's some overhead, so only delay by 249 here
    }
}

/* TI CC2540 USB Dongle Rev 1.0: P1.0 drives R32 via R91. */
void disableUsbPullup()
{
    P1SEL &= ~1;
    P1_0 = 0;
    P1DIR |= 1;
}

void enableUsbPullup()
{
    P1SEL &= ~1;
    P1_0 = 1;
    P1DIR |= 1;
}

uint8 vinPowerPresent()
{
    return 1;
}

/* empty interrupt 17 to make sure the interrupt table generated
 * by SDCC is long enough */
void isr_wdt() __interrupt(17) {}
