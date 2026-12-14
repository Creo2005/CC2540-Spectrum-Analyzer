#include "combined_protocol.h"

uint8_t combined_command_mode(uint8_t command)
{
    switch (command) {
    case PROTO_START_SCAN:
    case PROTO_STOP_SCAN:
    case PROTO_RESET_HOLD:
        return RF_MODE_SPECTRUM;
    case PROTO_BLE_START:
    case PROTO_BLE_STOP:
        return RF_MODE_BLE;
    default:
        return RF_MODE_IDLE;
    }
}

uint8_t combined_start_allowed(uint8_t mode)
{
    uint8_t current = rf_mode_current();
    if (mode != RF_MODE_SPECTRUM && mode != RF_MODE_BLE) return 0;
    if (rf_mode_busy()) return 0;
    return current == RF_MODE_IDLE || current == mode;
}

uint8_t combined_stop_allowed(uint8_t mode)
{
    uint8_t current = rf_mode_current();
    if (mode != RF_MODE_SPECTRUM && mode != RF_MODE_BLE) return 0;
    if (rf_mode_busy()) return 0;
    return current == RF_MODE_IDLE || current == mode;
}
