#ifndef BLE_DMA_V08_H
#define BLE_DMA_V08_H

#include <stdint.h>

#define BLE_DMA_CHANNEL_MASK 0x01U
#define BLE_DMA_ABORT_MASK 0x81U
#define BLE_DMA_DESCRIPTOR_SIZE 8U
#define BLE_DMA_SRC_H 0x70U
#define BLE_DMA_SRC_L 0xD9U
#define BLE_DMA_CFG0 0x20U
#define BLE_DMA_CFG1 0x1AU
#define BLE_DMA_MIN_LENGTH 3U
#define BLE_DMA_MAX_LENGTH 66U

#define BLE_RF_IRQ_ENABLE_MASK 0x01U
#define BLE_RF_IRQ_FLAG_MASK 0x03U
#define BLE_RF_EVENT_MASK 0x05U
#define BLE_RF_ERROR_MASK 0x7FU

#define BLE_DMA_ISR_NUMBER 8
#define BLE_RF_ISR_NUMBER 16
#define BLE_RFERR_ISR_NUMBER 0

#define BLE_RX_BUFFER_COUNT 2U

void ble_dma_init(void);
void ble_dma_abort(void);
uint8_t ble_dma_start(__xdata uint8_t *destination, uint8_t length);
uint8_t ble_dma_done(void);
uint8_t ble_dma_busy(void);

#endif
