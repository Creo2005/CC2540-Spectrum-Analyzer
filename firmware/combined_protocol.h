#ifndef COMBINED_PROTOCOL_H
#define COMBINED_PROTOCOL_H

#include "combined_mode.h"
#include "ble_protocol_isr_v082.h"

#define PROTO_RX_DETAIL_GET 0x15U
#define PROTO_RX_DETAIL 0x95U
#define COMBINED_INFO_SIZE 16U
#define COMBINED_SPECTRUM_STATUS_SIZE 20U
#define COMBINED_SPECTRUM_DATA_SIZE 216U
#define COMBINED_BLE_STATUS_SIZE 44U
#define COMBINED_BLE_ISR_STATUS_SIZE 32U
#define COMBINED_BLE_CHANNEL_STATUS_SIZE 60U

#define COMBINED_ERR_UNKNOWN 1U
#define COMBINED_ERR_LENGTH 2U
#define COMBINED_ERR_BUSY 3U
#define COMBINED_ERR_RF 4U

#if PROTO_VERSION != 1U || PROTO_MAX_PAYLOAD != 512U
#error Incompatible transport protocol
#endif

#if PROTO_START_SCAN != 0x03U || PROTO_STOP_SCAN != 0x04U || PROTO_BLE_START != 0x10U || PROTO_BLE_STOP != 0x11U
#error Incompatible command identifiers
#endif

uint8_t combined_reply_info(uint16_t seq);
uint8_t combined_reply_ack(uint16_t seq, uint8_t command);
uint8_t combined_reply_error(uint16_t seq, uint8_t command, uint8_t error);

#endif
