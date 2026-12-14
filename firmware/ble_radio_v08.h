#ifndef BLE_RADIO_H
#define BLE_RADIO_H
#include <stdint.h>

#define BLE_RFPM_SIZE 3582U
#define BLE_CHANNEL_MIN 37U
#define BLE_CHANNEL_MAX 39U
#define BLE_ACCESS_ADDRESS 0x8E89BED6UL
#define BLE_FIFO_MAX 68U
#define BLE_RX_NONE 0U
#define BLE_RX_OK 1U
#define BLE_RX_BAD_CRC 2U
#define BLE_RX_ERROR 3U

typedef struct {
    uint8_t channel;
    uint8_t flags;
    uint8_t fifo_length;
    uint8_t captured_length;
    uint8_t rssi_raw;
    uint8_t lle_6060_raw;
    int16_t rssi_dbm;
    uint8_t data[BLE_FIFO_MAX];
} ble_packet_t;

extern const __code uint8_t ble_rfpm[BLE_RFPM_SIZE];
uint8_t ble_radio_load_rfpm(void);
uint8_t ble_radio_init(void);
uint8_t ble_radio_set_channel(uint8_t channel);
uint8_t ble_radio_start(void);
uint8_t ble_radio_stop(void);
uint8_t ble_radio_poll(__xdata ble_packet_t *packet);

#endif
