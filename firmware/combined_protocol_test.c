#include "combined_protocol.h"

volatile __xdata __at(0x0100) uint8_t test_result;
volatile __xdata __at(0x0101) uint8_t test_done;

static uint8_t check_frame(uint8_t type, uint16_t seq, uint16_t len)
{
    uint16_t crc;
    if (proto_tx_len != len + 10U || proto_tx_pos != 0) return 0;
    if (proto_tx[0] != 0xAA || proto_tx[1] != 0x55 || proto_tx[2] != 1 || proto_tx[3] != type) return 0;
    if (proto_tx[4] != (uint8_t)seq || proto_tx[5] != (uint8_t)(seq >> 8)) return 0;
    if (proto_tx[6] != (uint8_t)len || proto_tx[7] != (uint8_t)(len >> 8)) return 0;
    crc = proto_crc16(&proto_tx[2], len + 6U);
    if (proto_tx[len+8U] != (uint8_t)crc || proto_tx[len+9U] != (uint8_t)(crc >> 8)) return 0;
    return 1;
}

static __xdata uint8_t saved_frame[26];

static uint8_t check_busy_tx(void)
{
    uint8_t i;
    proto_init();
    if (!combined_reply_info(0x4321U)) return 11;
    for (i = 0; i < 26; i++) saved_frame[i] = proto_tx[i];
    proto_tx_pos = 5;
    if (combined_reply_info(0x1111U)) return 12;
    if (combined_reply_ack(0x2222U, PROTO_BLE_START)) return 13;
    if (combined_reply_error(0x3333U, PROTO_START_SCAN, COMBINED_ERR_BUSY)) return 14;
    if (proto_tx_len != 26 || proto_tx_pos != 5) return 15;
    for (i = 0; i < 26; i++) if (saved_frame[i] != proto_tx[i]) return 16;
    proto_tx_pos = proto_tx_len;
    if (!combined_reply_ack(0x4444U, PROTO_BLE_STOP)) return 17;
    if (!check_frame(PROTO_ACK, 0x4444U, 2U)) return 18;
    return 0;
}

static uint8_t selftest(void)
{
    proto_init();
    combined_reply_info(0x1234U);
    if (!check_frame(PROTO_DEVICE_INFO, 0x1234U, 16U)) return 1;
    if (proto_tx[8] != 1 || proto_tx[9] != 4 || proto_tx[10] != 0 || proto_tx[11] != 2) return 2;
    if (proto_tx[12] != 0x40 || proto_tx[13] != 0x25) return 3;
    if (proto_tx[14] != 0x62 || proto_tx[15] != 0x09 || proto_tx[16] != 0xB0 || proto_tx[17] != 0x09) return 4;
    if (proto_tx[18] != 2 || proto_tx[19] != 40) return 5;
    if (proto_tx[20] != 0 || proto_tx[21] != 2 || proto_tx[22] != 7 || proto_tx[23] != 0) return 6;
    proto_init();
    combined_reply_ack(0x5678U, PROTO_BLE_START);
    if (!check_frame(PROTO_ACK, 0x5678U, 2U)) return 7;
    if (proto_tx[8] != PROTO_BLE_START || proto_tx[9] != 0) return 8;
    proto_init();
    combined_reply_error(0xABCDU, PROTO_START_SCAN, COMBINED_ERR_BUSY);
    if (!check_frame(PROTO_ERROR, 0xABCDU, 2U)) return 9;
    if (proto_tx[8] != PROTO_START_SCAN || proto_tx[9] != COMBINED_ERR_BUSY) return 10;
    return 0;
}

void main(void)
{
    test_done = 0;
    test_result = 0xFF;
    test_result = selftest();
    if (!test_result) test_result = check_busy_tx();
    test_done = 0xA5;
    while (1) {}
}
