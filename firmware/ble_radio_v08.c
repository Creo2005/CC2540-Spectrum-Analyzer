#include "ble_regs_v08.h"
#include "ble_radio_v08.h"
#include "clock.h"

static uint8_t current_channel = 37;

static uint8_t wait_idle(void)
{
    uint16_t timeout = 65535;
    while (RFST != 0) {
        if (--timeout == 0) return 0;
    }
    return 1;
}

uint8_t ble_radio_load_rfpm(void)
{
    uint16_t i;
    RFPMAL = 0;
    RFPMAH = 0;
    for (i = 0; i < BLE_RFPM_SIZE; i++) RFPMD = ble_rfpm[i];
    RFPMAL = 0;
    RFPMAH = 0;
    for (i = 0; i < BLE_RFPM_SIZE; i++) {
        if (RFPMD != ble_rfpm[i]) return 0;
    }
    return 1;
}

uint8_t ble_radio_init(void)
{
    uint16_t timeout = 65535;
    EA = 0;
    if (!ble_radio_load_rfpm()) return 0;
    T2EVTCFG = 0x77;
    LLECTRL = 0x01;
    RFIRQF1 = 0x7F;
    RFST = 0x06;
    while (!(RFIRQF1 & RF_PINGRSP)) {
        if (--timeout == 0) return 0;
    }
    RFIRQF1 = 0x7F;
    if (!wait_idle()) return 0;
    FRMCTRL0 = 0x40;
    MDMCTRL1 = 0x48;

    RXCTRL = 0x3F;
    FSCTRL = 0x5A;
    LNAGAIN = 0x7F;
    TXFILTCFG = 0x07;
    MDMTEST1 = 0x0F;
    ACOMPQS = 0x16;
    return ble_radio_set_channel(37);
}

uint8_t ble_radio_stop(void)
{
    RFST = 0x01;
    return wait_idle();
}

uint8_t ble_radio_set_channel(uint8_t channel)
{
    if (channel < 37 || channel > 39) return 0;
    if (!ble_radio_stop()) return 0;
    RFST = RF_FIFO_RESET_BOTH;
    SW_LEN = 0x20;
    SW0 = 0xD6;
    SW1 = 0xBE;
    SW2 = 0x89;
    SW3 = 0x8E;
    MDMTEST1 = (channel == 39) ? 0x0F : 0x25;
    FREQCTRL = (channel == 37) ? 0x18 : ((channel == 38) ? 0x30 : 0x64);
    XREG(0x605F) = 0;
    XREG(0x6051) = 1;
    XREG(0x6052) = 0x85;
    XREG(0x6053) = 0x40 | channel;
    XREG(0x6054) = 0;
    XREG(0x6055) = 0x55;
    XREG(0x6056) = 0x55;
    XREG(0x6057) = 0x55;
    XREG(0x605A) = 0;
    XREG(0x605B) = 0;
    XREG(0x605C) = 0;
    XREG(0x605D) = 0;
    T2IRQF &= 0xDF;
    T2IRQM &= 0xDF;
    current_channel = channel;
    return 1;
}

uint8_t ble_radio_start(void)
{
    if (!wait_idle()) return 0;
    RFST = RF_FIFO_RESET_BOTH;
    RFIRQF0 = 0;
    RFIRQF1 = 0;
    RFERRF = 0;
    RFST = 0x18;
    return 1;
}

uint8_t ble_radio_poll(__xdata ble_packet_t *packet)
{
    uint8_t flags = RFIRQF1;
    uint8_t n;
    uint8_t i;
    if (RFERRF) return BLE_RX_ERROR;
    if (!(flags & (RF_RXOK | RF_RXNOK))) return BLE_RX_NONE;
    packet->channel = current_channel;
    packet->flags = flags;
    packet->rssi_raw = RSSI;
    packet->lle_6060_raw = BLE_RSSI_RAW;
    packet->rssi_dbm = (int16_t)packet->lle_6060_raw - 94;
    n = RFRXFLEN;
    packet->fifo_length = n;
    packet->captured_length = 0;
    if (n > BLE_FIFO_MAX) return BLE_RX_ERROR;
    for (i = 0; i < n; i++) {
        if (!(RFFSTATUS & RF_RXAVAIL)) break;
        packet->data[i] = RFD;
        packet->captured_length++;
    }
    RFIRQF1 = (uint8_t)~(flags & (RF_RXOK | RF_RXNOK));
    if (packet->captured_length != n || n < 5) return BLE_RX_ERROR;
    RFST = RF_FIFO_DEALLOC_RX;
    for (i = n; i < BLE_FIFO_MAX; i++) packet->data[i] = 0;
    if (flags & RF_RXNOK) return BLE_RX_BAD_CRC;
    return BLE_RX_OK;
}

