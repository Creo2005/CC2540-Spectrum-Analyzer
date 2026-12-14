#include "combined_mode.h"

static uint8_t current_mode = RF_MODE_IDLE;
static uint8_t requested_mode = RF_MODE_IDLE;
static uint8_t transition_busy = 0;
static uint8_t last_error = RF_MODE_OK;

void rf_mode_init(void)
{
    current_mode = RF_MODE_IDLE;
    requested_mode = RF_MODE_IDLE;
    transition_busy = 0;
    last_error = RF_MODE_OK;
}

uint8_t rf_mode_current(void)
{
    return current_mode;
}

uint8_t rf_mode_requested(void)
{
    return requested_mode;
}

uint8_t rf_mode_busy(void)
{
    return transition_busy;
}

uint8_t rf_mode_error(void)
{
    return last_error;
}

uint8_t rf_mode_request(uint8_t mode)
{
    if (mode > RF_MODE_BLE) return RF_MODE_ERR_INVALID;
    if (transition_busy) return RF_MODE_ERR_BUSY;
    if (mode == current_mode) return RF_MODE_OK;
    requested_mode = mode;
    transition_busy = 1;
    last_error = RF_MODE_OK;
    return RF_MODE_OK;
}

void rf_mode_complete(void)
{
    if (!transition_busy || last_error != RF_MODE_OK) return;
    current_mode = requested_mode;
    transition_busy = 0;
    last_error = RF_MODE_OK;
}

void rf_mode_fail(uint8_t error, uint8_t rf_stopped)
{
    last_error = error;
    if (rf_stopped) {
        current_mode = RF_MODE_IDLE;
        requested_mode = RF_MODE_IDLE;
        transition_busy = 0;
    } else {
        transition_busy = 1;
    }
}
