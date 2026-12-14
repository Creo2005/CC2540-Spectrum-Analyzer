#ifndef COMBINED_RF_H
#define COMBINED_RF_H
#include <stdint.h>
uint8_t combined_rf_stop(void);
uint8_t combined_rf_init_spectrum(void);
uint8_t combined_rf_init_ble(void);
uint8_t combined_rf_transition(void);
#endif
