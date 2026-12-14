#include "combined_protocol.h"
#include "combined_dispatch.h"

uint8_t combined_dispatch(void)
{
    uint8_t command;
    uint16_t seq, len;
    if (!proto_rx_ready || proto_tx_pos < proto_tx_len) return DISPATCH_NONE;
    command = proto_rx[3];
    seq = (uint16_t)proto_rx[4] | ((uint16_t)proto_rx[5] << 8);
    len = (uint16_t)proto_rx[6] | ((uint16_t)proto_rx[7] << 8);
    if (len != 0) {
        combined_reply_error(seq, command, COMBINED_ERR_LENGTH);
    } else {
        switch (command) {
        case PROTO_GET_INFO:
            combined_reply_info(seq);
            break;
        case PROTO_GET_STATUS:
        case PROTO_START_SCAN:
        case PROTO_STOP_SCAN:
        case PROTO_RESET_HOLD:
            return DISPATCH_SPECTRUM;
        case PROTO_BLE_START:
        case PROTO_BLE_STOP:
        case PROTO_RX_DETAIL_GET:
        case PROTO_BLE_GET_STATUS:
        case PROTO_BLE_ISR_GET_STATUS:
        case PROTO_BLE_CHANNEL_GET_STATUS:
            return DISPATCH_BLE;
        default:
            combined_reply_error(seq, command, COMBINED_ERR_UNKNOWN);
            break;
        }
    }
    proto_rx_reset();
    return DISPATCH_HANDLED;
}
