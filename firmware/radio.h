#ifndef RADIO_H
#define RADIO_H
#include <stdint.h>
#define RFPM_SIZE 3200U
#define RADIO_FREQ_MIN 2402U
#define RADIO_FREQ_MAX 2480U
#define RADIO_RSSI_OFFSET 98
#define RADIO_RSSI_INVALID (-32768)
#define RADIO_RX_ACTIVE 0x01
#define RADIO_PLL_LOCK 0x04
extern const __code uint8_t rfpm[RFPM_SIZE];
void radio_load_rfpm(void);
uint8_t radio_verify_rfpm(void);
uint8_t radio_init(void);
uint8_t radio_set_frequency(uint16_t freq_mhz);
void radio_rx_start(void);
void radio_rx_stop(void);
uint8_t radio_wait_lock(void);
int16_t radio_read_rssi(void);
#endif
