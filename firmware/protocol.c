#include "protocol.h"

__xdata uint8_t proto_rx[PROTO_MAX_FRAME];
__xdata uint8_t proto_tx[PROTO_MAX_FRAME];
uint16_t proto_tx_len;
uint16_t proto_tx_pos;
uint8_t proto_rx_ready;
static uint16_t rx_pos;
static uint16_t rx_expected;

uint16_t proto_crc16(const __xdata uint8_t *p, uint16_t len)
{
    uint16_t crc = 0xFFFFU;
    uint8_t i;
    while (len--) {
        crc ^= (uint16_t)(*p++) << 8;
        for (i = 0; i < 8; i++)
            crc = (crc & 0x8000U) ? (uint16_t)((crc << 1) ^ 0x1021U) : (uint16_t)(crc << 1);
    }
    return crc;
}

void proto_rx_reset(void)
{
    rx_pos = 0;
    rx_expected = 0;
    proto_rx_ready = 0;
}

void proto_init(void)
{
    proto_rx_reset();
    proto_tx_len = 0;
    proto_tx_pos = 0;
}

void proto_rx_byte(uint8_t b)
{
    uint16_t len, crc;
    if (proto_rx_ready) return;
    if (rx_pos == 0) {
        if (b == 0xAA) proto_rx[rx_pos++] = b;
        return;
    }
    if (rx_pos == 1) {
        if (b == 0x55) proto_rx[rx_pos++] = b;
        else if (b != 0xAA) proto_rx_reset();
        return;
    }
    if (rx_pos >= PROTO_MAX_FRAME) { proto_rx_reset(); return; }
    proto_rx[rx_pos++] = b;
    if (rx_pos == 8) {
        len = (uint16_t)proto_rx[6] | ((uint16_t)proto_rx[7] << 8);
        if (proto_rx[2] != PROTO_VERSION || len > PROTO_MAX_PAYLOAD) {
            proto_rx_reset(); return;
        }
        rx_expected = len + 10U;
    }
    if (rx_expected && rx_pos == rx_expected) {
        crc = (uint16_t)proto_rx[rx_pos-2] | ((uint16_t)proto_rx[rx_pos-1] << 8);
        if (crc == proto_crc16(&proto_rx[2], rx_pos-4U)) proto_rx_ready = 1;
        else proto_rx_reset();
    }
}

/* Caller fills payload at proto_tx[8] only when TX is idle. */
uint8_t proto_tx_build(uint8_t type, uint16_t seq, uint16_t len)
{
    uint16_t crc;
    if (proto_tx_pos < proto_tx_len || len > PROTO_MAX_PAYLOAD) return 0;
    proto_tx[0] = 0xAA;
    proto_tx[1] = 0x55;
    proto_tx[2] = PROTO_VERSION;
    proto_tx[3] = type;
    proto_tx[4] = (uint8_t)seq;
    proto_tx[5] = (uint8_t)(seq >> 8);
    proto_tx[6] = (uint8_t)len;
    proto_tx[7] = (uint8_t)(len >> 8);
    crc = proto_crc16(&proto_tx[2], len+6U);
    proto_tx[len+8U] = (uint8_t)crc;
    proto_tx[len+9U] = (uint8_t)(crc >> 8);
    proto_tx_pos = 0;
    proto_tx_len = len+10U;
    return 1;
}
