#include "combined_rx.c"
volatile __xdata __at(0x100) uint8_t result;
volatile __xdata __at(0x101) uint8_t done;
static __xdata ble_packet_t packet;
static uint8_t starts;
uint8_t ble_radio_start(void) { starts++; return 1; }
uint8_t ble_radio_stop(void) { return 1; }
uint8_t ble_radio_set_channel(uint8_t ch) { return ch == 37; }
uint16_t timer1_now(void) { return 0; }

/* Use the old bitwise algorithm as an independent reference. */
static void fill(uint8_t n)
{
    uint8_t i, j;
    uint32_t crc = 0xAAAAAAUL;
    for (i = 0; i < n-3U; i++) {
        packet.data[i] = (uint8_t)(i * 31U + n);
        crc ^= packet.data[i];
        for (j = 0; j < 8; j++)
            crc = (crc >> 1) ^ ((crc & 1) ? 0xDA6000UL : 0UL);
    }
    for (j = 0; j < 3; j++) {
        packet.data[i++] = (uint8_t)crc;
        crc >>= 8;
    }
}
static uint8_t check(void)
{
    uint8_t i, j;
    ble_rx_isr_init();
    for (i = 5; i <= 68; i++) {
        fill(i);
        if (!isr_check_crc24(packet.data, i)) return 1;
        packet.data[0] ^= 1;
        if (isr_check_crc24(packet.data, i)) return 2;
    }
    if (isr_check_crc24(packet.data, 4) || isr_check_crc24(packet.data, 69)) return 3;
    rx_running = 1;
    fill(11);
    for (i = 0; i < BLE_ISR_BUFFER_COUNT; i++) {
        rx_buffers[i].captured_length = 11;
        rx_buffers[i].flags = i;
        for (j = 0; j < 11; j++) rx_buffers[i].data[j] = packet.data[j];
        rx_state[i] = BLE_ISR_READY;
    }
    recovery_pending = 1;
    for (i = 0; i < BLE_ISR_BUFFER_COUNT; i++) {
        ble_rx_isr_service();
        if (starts || ble_rx_isr_can_switch()) return 4;
        if (ble_rx_isr_poll(&packet) != BLE_RX_OK || packet.flags != i) return 5;
    }
    if (read_index || isr_buffer_dropped || isr_sw_crc_ok != 8) return 6;
    ble_rx_isr_service();
    EA = 0;
    if (starts != 1 || recovery_pending || rx_detail[RX_RECOVERY] != 1) return 7;
    if (isr_buffer_dropped || rx_detail[RX_STOP_DISCARD]) return 8;
    read_index = write_index = 6;
    rx_state[6] = BLE_ISR_READY;
    if (ble_rx_isr_can_switch()) return 9;
    ble_rx_isr_stop();
    if (isr_buffer_dropped != 1 || rx_detail[RX_STOP_DISCARD] != 1) return 10;
    return 0;
}
void main(void)
{
    done = 0;
    result = check();
    done = 0xA5;
    while (1) {}
}
