#include "combined_protocol.h"
#include "combined_dispatch.h"

volatile __xdata __at(0x0100) uint8_t test_result;
volatile __xdata __at(0x0101) uint8_t test_done;

static void request(uint8_t command, uint8_t len)
{
    uint8_t i;
    proto_init();
    proto_tx[8] = 0x42;
    proto_tx_build(command, 0x1234U, len);
    for (i = 0; i < proto_tx_len; i++) proto_rx_byte(proto_tx[i]);
    proto_tx_pos = proto_tx_len;
}

static uint8_t route(uint8_t command, uint8_t expected)
{
    request(command, 0);
    if (!proto_rx_ready) return 0;
    if (combined_dispatch() != expected) return 0;
    return proto_rx_ready && proto_rx[3] == command && proto_rx[4] == 0x34 && proto_rx[5] == 0x12 && proto_tx_pos == proto_tx_len;
}

static uint8_t selftest(void)
{
    proto_init();
    if (combined_dispatch() != DISPATCH_NONE) return 1;
    request(PROTO_GET_INFO, 0);
    if (combined_dispatch() != DISPATCH_HANDLED || proto_rx_ready) return 2;
    if (proto_tx[3] != PROTO_DEVICE_INFO || proto_tx_len != 26 || proto_tx[4] != 0x34 || proto_tx[5] != 0x12) return 3;
    if (!route(PROTO_GET_STATUS, DISPATCH_SPECTRUM)) return 4;
    if (!route(PROTO_START_SCAN, DISPATCH_SPECTRUM)) return 5;
    if (!route(PROTO_STOP_SCAN, DISPATCH_SPECTRUM)) return 6;
    if (!route(PROTO_RESET_HOLD, DISPATCH_SPECTRUM)) return 7;
    if (!route(PROTO_BLE_START, DISPATCH_BLE)) return 8;
    if (!route(PROTO_BLE_STOP, DISPATCH_BLE)) return 9;
    if (!route(PROTO_BLE_GET_STATUS, DISPATCH_BLE)) return 10;
    if (!route(PROTO_BLE_ISR_GET_STATUS, DISPATCH_BLE)) return 11;
    if (!route(PROTO_BLE_CHANNEL_GET_STATUS, DISPATCH_BLE)) return 12;
    request(0x7F, 0);
    if (combined_dispatch() != DISPATCH_HANDLED || proto_rx_ready || proto_tx[3] != PROTO_ERROR || proto_tx[8] != 0x7F || proto_tx[9] != COMBINED_ERR_UNKNOWN) return 13;
    request(PROTO_BLE_START, 1);
    if (combined_dispatch() != DISPATCH_HANDLED || proto_rx_ready || proto_tx[3] != PROTO_ERROR || proto_tx[8] != PROTO_BLE_START || proto_tx[9] != COMBINED_ERR_LENGTH) return 14;
    request(PROTO_GET_INFO, 0);
    proto_tx_pos = 0;
    if (combined_dispatch() != DISPATCH_NONE || !proto_rx_ready || proto_tx_pos != 0 || proto_tx[3] != PROTO_GET_INFO) return 15;
    proto_tx_pos = proto_tx_len;
    if (combined_dispatch() != DISPATCH_HANDLED || proto_rx_ready || proto_tx[3] != PROTO_DEVICE_INFO) return 16;
    return 0;
}

void main(void)
{
    test_done = 0;
    test_result = 0xFF;
    test_result = selftest();
    test_done = 0xA5;
    while (1) {}
}
