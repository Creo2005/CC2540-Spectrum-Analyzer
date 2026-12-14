#include "combined_protocol.h"
#include "combined_router.h"
#include "combined_rf.h"
#include "combined_control.h"

uint8_t combined_control_command(void)
{
    uint8_t command, mode, target, allowed, result;
    uint16_t seq;
    if (!proto_rx_ready || proto_tx_pos < proto_tx_len) return 0;
    command = proto_rx[3];
    seq = (uint16_t)proto_rx[4] | ((uint16_t)proto_rx[5] << 8);
    mode = combined_command_mode(command);
    switch (command) {
    case PROTO_START_SCAN:
    case PROTO_BLE_START:
        target = mode;
        allowed = combined_start_allowed(mode);
        break;
    case PROTO_STOP_SCAN:
    case PROTO_BLE_STOP:
        target = RF_MODE_IDLE;
        allowed = combined_stop_allowed(mode);
        break;
    default:
        return 0;
    }
    if (proto_rx[6] || proto_rx[7]) {
        combined_reply_error(seq, command, COMBINED_ERR_LENGTH);
    } else if (!allowed) {
        combined_reply_error(seq, command, COMBINED_ERR_BUSY);
    } else if (rf_mode_current() == target) {
        combined_reply_ack(seq, command);
    } else {
        result = rf_mode_request(target);
        if (result == RF_MODE_OK) result = combined_rf_transition();
        if (result == RF_MODE_OK) {
            combined_reply_ack(seq, command);
        } else {
            combined_reply_error(seq, command, COMBINED_ERR_RF);
        }
    }
    proto_rx_reset();
    return 1;
}
