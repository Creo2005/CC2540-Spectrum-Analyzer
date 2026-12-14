#include "combined_protocol.h"
#include "combined_router.h"

volatile __xdata __at(0x0100) uint8_t test_result;
volatile __xdata __at(0x0101) uint8_t test_done;

static uint8_t selftest(void)
{
    rf_mode_init();
    if (combined_command_mode(PROTO_START_SCAN) != RF_MODE_SPECTRUM) return 1;
    if (combined_command_mode(PROTO_STOP_SCAN) != RF_MODE_SPECTRUM) return 2;
    if (combined_command_mode(PROTO_RESET_HOLD) != RF_MODE_SPECTRUM) return 3;
    if (combined_command_mode(PROTO_BLE_START) != RF_MODE_BLE) return 4;
    if (combined_command_mode(PROTO_BLE_STOP) != RF_MODE_BLE) return 5;
    if (combined_command_mode(PROTO_GET_INFO) != RF_MODE_IDLE) return 6;
    if (!combined_start_allowed(RF_MODE_SPECTRUM)) return 7;
    if (!combined_start_allowed(RF_MODE_BLE)) return 8;
    if (combined_start_allowed(255) || combined_stop_allowed(255)) return 9;
    rf_mode_request(RF_MODE_SPECTRUM);
    if (combined_start_allowed(RF_MODE_SPECTRUM) || combined_start_allowed(RF_MODE_BLE)) return 10;
    if (combined_stop_allowed(RF_MODE_SPECTRUM) || combined_stop_allowed(RF_MODE_BLE)) return 11;
    rf_mode_complete();
    if (!combined_start_allowed(RF_MODE_SPECTRUM) || combined_start_allowed(RF_MODE_BLE)) return 12;
    if (!combined_stop_allowed(RF_MODE_SPECTRUM) || combined_stop_allowed(RF_MODE_BLE)) return 13;
    rf_mode_request(RF_MODE_IDLE);
    rf_mode_complete();
    if (!combined_start_allowed(RF_MODE_BLE)) return 14;
    rf_mode_request(RF_MODE_BLE);
    rf_mode_complete();
    if (!combined_start_allowed(RF_MODE_BLE) || combined_start_allowed(RF_MODE_SPECTRUM)) return 15;
    if (!combined_stop_allowed(RF_MODE_BLE) || combined_stop_allowed(RF_MODE_SPECTRUM)) return 16;
    rf_mode_request(RF_MODE_IDLE);
    rf_mode_fail(RF_MODE_ERR_STOP, 0);
    if (combined_start_allowed(RF_MODE_BLE) || combined_start_allowed(RF_MODE_SPECTRUM)) return 17;
    if (combined_stop_allowed(RF_MODE_BLE) || combined_stop_allowed(RF_MODE_SPECTRUM)) return 18;
    return 0;
}

void main(void)
{
    test_done = 0;
    test_result = 0xFF;
    test_result = selftest();
    test_done = 0xA5;
    while (1) {}
}
