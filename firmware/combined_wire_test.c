#include "cc254x_types.h"
#include "cc254x_map.h"
#include "usb_com.h"
#define usbComRxAvailable() 0
#include "combined_usb.c"

volatile __xdata __at(0x1f00) uint8_t result;
volatile __xdata __at(0x1f01) uint8_t done;
volatile __xdata __at(0x1d00) uint8_t wire[261];
static __xdata ble_packet_t packet;
static uint8_t fail_stop;

uint8_t combined_rf_transition(void)
{
    if (fail_stop) {
        rf_mode_fail(RF_MODE_ERR_STOP, 0);
        return RF_MODE_ERR_STOP;
    }
    rf_mode_complete();
    return RF_MODE_OK;
}

static uint8_t command(uint8_t type)
{
    uint8_t i;
    proto_tx_pos = proto_tx_len;
    proto_tx_build(type, 9, 0);
    for (i = 0; i < 10; i++) proto_rx_byte(proto_tx[i]);
    proto_tx_pos = proto_tx_len;
    if (!proto_rx_ready) return 0;
    handle_command();
    return proto_tx[3];
}

static uint8_t check(void)
{
    uint8_t i;
    rf_mode_init();
    combined_spectrum_init();
    proto_init();
    reset_stream();
    ble_session_active = 1;
    if (command(PROTO_START_SCAN) != PROTO_ACK || !scan_enabled) return 1;
    scan_index = 17;
    if (command(PROTO_START_SCAN) != PROTO_ACK || scan_index != 17) return 2;
    if (command(PROTO_BLE_START) != PROTO_ERROR || !scan_enabled || ble_stream_enabled) return 3;
    scan_count = 65538UL;
    scan_time_us = 88000UL;
    scan_min[0] = -145;
    scan_avg[0] = -73;
    scan_max[0] = -53;
    scan_hold[0] = -50;
    scan_error[0] = 0;
    combined_publish();
    if (scan_dropped_frames != 1 || proto_tx[3] != PROTO_ERROR) return 4;
    proto_tx_pos = proto_tx_len;
    combined_publish();
    if (proto_tx_len != 226) return 5;
    for (i = 0; i < 226; i++) wire[i] = proto_tx[i];
    if (command(PROTO_STOP_SCAN) != PROTO_ACK || scan_enabled || scan_index) return 6;
    if (command(PROTO_BLE_START) != PROTO_ACK || !ble_stream_enabled) return 7;
    if (command(PROTO_START_SCAN) != PROTO_ERROR || scan_enabled) return 8;
    if (command(PROTO_BLE_GET_STATUS) != PROTO_BLE_STATUS || proto_tx_len != 54) return 9;
    rx_detail[RX_RING_FULL] = 258;
    rx_error_bits = 5;
    if (command(PROTO_RX_DETAIL_GET) != PROTO_RX_DETAIL || proto_tx_len != 51 ||
        proto_tx[12] != 2 || proto_tx[13] != 1 || proto_tx[48] != 5) return 15;
    packet.channel = 38;
    packet.rssi_dbm = -61;
    packet.fifo_length = packet.captured_length = 11;
    packet.data[1] = 6;
    if (!ble_queue_push(&packet)) return 13;
    proto_tx_pos = proto_tx_len;
    publish_packet();
    if (proto_tx_len != 35 || ble_queue_count()) return 14;
    for (i = 0; i < 35; i++) wire[226U + i] = proto_tx[i];
    combined_disconnect();
    if (ble_stream_enabled || rf_mode_current()) return 10;
    if (command(PROTO_START_SCAN) != PROTO_ACK) return 11;
    fail_stop = 1;
    if (command(PROTO_STOP_SCAN) != PROTO_ERROR || scan_enabled || !rf_mode_busy()) return 12;
    return 0;
}

void main(void)
{
    done = 0;
    result = check();
    done = 0xa5;
    while (1) {}
}
