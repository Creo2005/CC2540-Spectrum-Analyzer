#include "combined_protocol.h"

static void put16(uint16_t pos, uint16_t value)
{
    proto_tx[pos] = (uint8_t)value;
    proto_tx[pos + 1U] = (uint8_t)(value >> 8);
}

uint8_t combined_reply_info(uint16_t seq)
{
    if (proto_tx_pos < proto_tx_len) return 0;
    proto_tx[8] = PROTO_VERSION;
    proto_tx[9] = COMBINED_FW_MAJOR;
    proto_tx[10] = COMBINED_FW_MINOR;
    proto_tx[11] = COMBINED_FW_PATCH;
    put16(12, 0x2540U);
    put16(14, 2402U);
    put16(16, 2480U);
    proto_tx[18] = 2U;
    proto_tx[19] = 40U;
    put16(20, PROTO_MAX_PAYLOAD);
    put16(22, COMBINED_CAPABILITIES);
    return proto_tx_build(PROTO_DEVICE_INFO, seq, COMBINED_INFO_SIZE);
}

uint8_t combined_reply_ack(uint16_t seq, uint8_t command)
{
    if (proto_tx_pos < proto_tx_len) return 0;
    proto_tx[8] = command;
    proto_tx[9] = 0;
    return proto_tx_build(PROTO_ACK, seq, 2U);
}

uint8_t combined_reply_error(uint16_t seq, uint8_t command, uint8_t error)
{
    if (proto_tx_pos < proto_tx_len) return 0;
    proto_tx[8] = command;
    proto_tx[9] = error;
    return proto_tx_build(PROTO_ERROR, seq, 2U);
}
