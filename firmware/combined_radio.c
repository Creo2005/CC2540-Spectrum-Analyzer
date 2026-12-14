/* V3 radio, combined build only. Caller stops RX before tuning. */
#include "cc2540.h"
#include "radio.h"

void radio_load_rfpm(void)
{
    uint16_t i;
    RFPMAL = 0;
    RFPMAH = 0;
    for (i = 0; i < RFPM_SIZE; i++) RFPMD = rfpm[i];
}

uint8_t radio_verify_rfpm(void)
{
    uint16_t i;
    RFPMAL = 0;
    RFPMAH = 0;
    for (i = 0; i < RFPM_SIZE; i++)
        if (RFPMD != rfpm[i]) return 0;
    return 1;
}

uint8_t radio_init(void)
{
    uint16_t i;
    radio_load_rfpm();
    if (!radio_verify_rfpm()) return 0;
    for (i = 0; i < 128; i++) XREG(0x6000 + i) = 0;
    LLECTRL = 0x01;
    SW0 = 0xD6;
    SW1 = 0xBE;
    SW2 = 0x89;
    SW3 = 0x8E;
    FREQCTRL = 0x18;
    MDMTEST1 = 0x25;
    TXPOWER = 0xF5;
    BSP_MODE = 0x01;
    RXCTRL = 0x33;
    FSCTRL = 0x55;
    LNAGAIN = 0x3A;
    FRMCTRL0 = 0x40;
    MDMCTRL1 = 0x48;
    TXFILTCFG = 0x07;
    SW_LEN = 0x20;
    MDMCTRL0 = 0x04;
    ACOMPQS = 0x16;
    return 1;
}

uint8_t radio_set_frequency(uint16_t freq_mhz)
{
    if (freq_mhz < RADIO_FREQ_MIN || freq_mhz > RADIO_FREQ_MAX) return 0;
    if (freq_mhz & 1) return 0;
    if (RFST || (RFSTAT & RADIO_RX_ACTIVE)) return 0;
    if (freq_mhz < 2442U)
    {
        FREQCTRL = (uint8_t)(freq_mhz - 2378U);
        MDMTEST1 = 0x25;
    }
    else
    {
        FREQCTRL = (uint8_t)(freq_mhz - 2380U);
        MDMTEST1 = 0x0F;
    }
    return 1;
}

void radio_rx_start(void)
{
    RFST = 0x02;
}

void radio_rx_stop(void)
{
    uint16_t timeout = 65535;
    RFST = 0x01;
    while ((RFST || (RFSTAT & RADIO_RX_ACTIVE)) && --timeout) {}
}

uint8_t radio_wait_lock(void)
{
    uint16_t timeout = 65535;
    while ((RFSTAT & 0x05) != 0x05)
        if (--timeout == 0) return 0;
    return 1;
}

int16_t radio_read_rssi(void)
{
    uint8_t raw = RSSI;
    if (raw == 0x80) return RADIO_RSSI_INVALID;
    return (int16_t)(int8_t)raw - RADIO_RSSI_OFFSET;
}
