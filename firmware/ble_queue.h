#ifndef BLE_QUEUE_H
#define BLE_QUEUE_H

#include <stdint.h>
#include "ble_radio.h"

#define BLE_QUEUE_CAPACITY 32U

void ble_queue_init(void);
uint8_t ble_queue_push(const __xdata ble_packet_t *packet);
const __xdata ble_packet_t *ble_queue_peek(void);
void ble_queue_pop(void);
uint8_t ble_queue_count(void);
uint32_t ble_queue_dropped(void);
uint8_t ble_queue_high_water(void);

#endif
