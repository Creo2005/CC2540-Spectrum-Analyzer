#ifndef COMBINED_MODE_H
#define COMBINED_MODE_H

#include <stdint.h>

#define COMBINED_FW_MAJOR 4U
#define COMBINED_FW_MINOR 0U
#define COMBINED_FW_PATCH 2U
#define COMBINED_CAPABILITIES 0x0007U

#define RF_MODE_IDLE 0U
#define RF_MODE_SPECTRUM 1U
#define RF_MODE_BLE 2U

#define RF_MODE_OK 0U
#define RF_MODE_ERR_INVALID 1U
#define RF_MODE_ERR_BUSY 2U
#define RF_MODE_ERR_STOP 3U
#define RF_MODE_ERR_INIT 4U

void rf_mode_init(void);
uint8_t rf_mode_current(void);
uint8_t rf_mode_requested(void);
uint8_t rf_mode_busy(void);
uint8_t rf_mode_error(void);
uint8_t rf_mode_request(uint8_t mode);
void rf_mode_complete(void);
void rf_mode_fail(uint8_t error, uint8_t rf_stopped);

#endif
