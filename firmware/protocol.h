#ifndef PROTOCOL_H
#define PROTOCOL_H
#include <stdint.h>
#define PROTO_VERSION 1U
#define PROTO_MAX_PAYLOAD 512U
#define PROTO_MAX_FRAME 522U
#define PROTO_GET_INFO 0x01
#define PROTO_GET_STATUS 0x02
#define PROTO_START_SCAN 0x03
#define PROTO_STOP_SCAN 0x04
#define PROTO_SET_CONFIG 0x05
#define PROTO_RESET_HOLD 0x06
#define PROTO_DEVICE_INFO 0x81
#define PROTO_DEVICE_STATUS 0x82
#define PROTO_SPECTRUM_DATA 0x90
#define PROTO_ACK 0xF0
#define PROTO_ERROR 0xF1
extern __xdata uint8_t proto_rx[PROTO_MAX_FRAME];
extern __xdata uint8_t proto_tx[PROTO_MAX_FRAME];
extern uint16_t proto_tx_len;
extern uint16_t proto_tx_pos;
extern uint8_t proto_rx_ready;
void proto_init(void);
void proto_rx_reset(void);
void proto_rx_byte(uint8_t b);
uint16_t proto_crc16(const __xdata uint8_t *p, uint16_t len);
uint8_t proto_tx_build(uint8_t type, uint16_t seq, uint16_t len);
#endif
