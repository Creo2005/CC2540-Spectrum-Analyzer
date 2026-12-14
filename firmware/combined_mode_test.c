#include "combined_mode.h"

uint8_t rf_mode_selftest(void)
{
    rf_mode_init();
    if (rf_mode_current() != RF_MODE_IDLE || rf_mode_busy()) return 1;
    if (rf_mode_request(255) != RF_MODE_ERR_INVALID) return 2;
    if (rf_mode_request(RF_MODE_SPECTRUM) != RF_MODE_OK) return 3;
    if (!rf_mode_busy() || rf_mode_requested() != RF_MODE_SPECTRUM) return 4;
    if (rf_mode_request(RF_MODE_BLE) != RF_MODE_ERR_BUSY) return 5;
    rf_mode_complete();
    if (rf_mode_current() != RF_MODE_SPECTRUM || rf_mode_busy()) return 6;
    if (rf_mode_request(RF_MODE_BLE) != RF_MODE_OK) return 7;
    rf_mode_complete();
    if (rf_mode_current() != RF_MODE_BLE || rf_mode_busy()) return 8;
    if (rf_mode_request(RF_MODE_IDLE) != RF_MODE_OK) return 9;
    rf_mode_complete();
    if (rf_mode_current() != RF_MODE_IDLE || rf_mode_busy()) return 10;
    if (rf_mode_request(RF_MODE_BLE) != RF_MODE_OK) return 11;
    rf_mode_fail(RF_MODE_ERR_INIT, 1);
    if (rf_mode_current() != RF_MODE_IDLE || rf_mode_busy() || rf_mode_error() != RF_MODE_ERR_INIT) return 12;
    if (rf_mode_request(RF_MODE_SPECTRUM) != RF_MODE_OK) return 13;
    rf_mode_complete();
    if (rf_mode_request(RF_MODE_BLE) != RF_MODE_OK) return 14;
    rf_mode_fail(RF_MODE_ERR_STOP, 0);
    rf_mode_complete();
    if (rf_mode_current() != RF_MODE_SPECTRUM || !rf_mode_busy() || rf_mode_error() != RF_MODE_ERR_STOP) return 15;
    if (rf_mode_request(RF_MODE_IDLE) != RF_MODE_ERR_BUSY) return 16;
    rf_mode_init();
    if (rf_mode_current() != RF_MODE_IDLE || rf_mode_busy() || rf_mode_error()) return 17;
    return 0;
}
