#ifndef COMBINED_RX_H
#define COMBINED_RX_H
#include <stdint.h>
#include "ble_radio_v08.h"

#define BLE_ISR_BUFFER_COUNT 8U
#define BLE_ISR_FREE 0U
#define BLE_ISR_DMA 1U
#define BLE_ISR_READY 2U
#define BLE_ISR_READING 3U
#define BLE_ISR_NO_BUFFER 0xFFU

#define BLE_SWITCH_BUSY 0U
#define BLE_SWITCH_OK 1U
#define BLE_SWITCH_ERROR 2U

void ble_rx_isr_init(void);
uint8_t ble_rx_isr_start(uint8_t channel);
uint8_t ble_rx_isr_stop(void);
uint8_t ble_rx_isr_poll(__xdata ble_packet_t *packet);
void ble_rx_isr_service(void);
uint8_t ble_rx_isr_can_switch(void);
uint8_t ble_rx_isr_switch_channel(uint8_t channel);

void ble_rf_isr(void) __interrupt(16);
void ble_dma_isr(void) __interrupt(8);
void ble_rferr_isr(void) __interrupt(0);

extern volatile __xdata uint32_t isr_rf_events;
extern volatile __xdata uint32_t isr_dma_completed;
extern volatile __xdata uint32_t isr_buffer_dropped;
extern volatile __xdata uint32_t isr_rf_errors;
extern volatile __xdata uint32_t isr_dma_timeouts;
extern volatile __xdata uint32_t isr_flag_both;
extern volatile __xdata uint32_t isr_sw_crc_ok;
extern volatile __xdata uint32_t isr_sw_crc_bad;

/* Session counters, in wire order. */
enum { RX_DMA_BUSY, RX_RING_FULL, RX_EMPTY_FIRST, RX_EMPTY_SECOND,
       RX_RF_IRQ, RX_DMA_ABORT, RX_STOP_DISCARD, RX_RECOVERY, RX_GUARDED, RX_SHORT, RX_DETAIL_COUNT };
extern volatile __xdata uint32_t rx_detail[RX_DETAIL_COUNT];
extern volatile __xdata uint8_t rx_error_bits;
#endif
