#include <stdint.h>
#include "cc2540.h"
#include "clock.h"
uint8_t clock_init(void)
{
    uint16_t timeout = 65535;
    CLKCONCMD = 0x80;
    while (CLKCONSTA != 0x80)
    {
        if (--timeout == 0) return 0;
    }
    return 1;
}

void timer1_init(void)
{
    T1CTL = 0x00;
    T1CNTL = 0;
    T1CTL = 0x09;
}

uint16_t timer1_now(void)
{
    uint8_t lo = T1CNTL;
    uint8_t hi = T1CNTH;
    return ((uint16_t)hi << 8) | lo;
}

void rf_delay_us(uint16_t us)
{
    uint16_t start = timer1_now();
    while ((uint16_t)(timer1_now() - start) < us) {}
}

