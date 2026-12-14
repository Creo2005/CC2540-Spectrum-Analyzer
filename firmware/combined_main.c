#include <stdint.h>
#include "ble_regs_v08.h"
#include "ble_radio_v08.h"
#include "combined_rx.h"
#include "clock.h"
#include "combined_usb.h"
#include "combined_mode.h"
#include "combined_spectrum.h"
#include "ble_queue.h"

void ISR_T4(void) __interrupt(12) __using(0);
void isr_wdt(void) __interrupt(17);

__sfr __at (0x93) _XPAGE;

volatile __xdata uint8_t diag[16];
volatile __xdata uint32_t packets_ok;
volatile __xdata uint32_t packets_crc;
volatile __xdata uint32_t packets_error;
volatile __xdata uint32_t restarts;
__xdata ble_packet_t work_packet;

#define BLE_DWELL_US 100000UL
volatile __xdata uint8_t active_channel;
volatile __xdata uint32_t channel_switches;
volatile __xdata uint32_t channel_ok[3];
volatile __xdata uint32_t channel_crc[3];
volatile __xdata uint32_t channel_error[3];
volatile __xdata uint32_t channel_visits[3];

volatile __xdata uint8_t queue_count;
volatile __xdata uint8_t queue_high_water;
volatile __xdata uint32_t queue_dropped;
volatile __xdata uint32_t queue_accepted;
volatile __xdata uint32_t channel_switch_busy;
volatile __xdata uint32_t channel_switch_errors;


static __xdata uint16_t previous;
static __xdata uint32_t elapsed_us;

/* RF ISR also latches T1CNTH by reading T1CNTL. */
static uint16_t read_time(void) __critical
{
    return timer1_now();
}

void combined_ble_begin(void)
{
    active_channel = 37;
    channel_visits[0]++;
    diag[0] = 4;
    diag[1] = 0;
    elapsed_us = 0;
    previous = read_time();
}

static void ble_tick(void)
{
    uint8_t result, ch_index, next_channel, switch_result;
    uint16_t now;
    now = read_time();
    elapsed_us += (uint16_t)(now - previous);
    previous = now;
    ch_index = active_channel - 37;

    ble_rx_isr_service();
    result = ble_rx_isr_poll(&work_packet);
    if (result == BLE_RX_OK || result == BLE_RX_BAD_CRC) ch_index = work_packet.channel - 37U;
    if (result == BLE_RX_OK) {
        packets_ok++;
        if (combined_usb_streaming()) {
            if (ble_queue_push(&work_packet)) queue_accepted++;
        }
        queue_count = ble_queue_count();
        queue_high_water = ble_queue_high_water();
        queue_dropped = ble_queue_dropped();
        channel_ok[ch_index]++;
    } else if (result == BLE_RX_BAD_CRC) {
        packets_crc++;
        channel_crc[ch_index]++;
    } else if (result == BLE_RX_ERROR) {
        packets_error++;
        channel_error[ch_index]++;

        if (!ble_rx_isr_stop()) { diag[1] = 4; combined_disconnect(); return; }
        if (!ble_rx_isr_start(active_channel)) { diag[1] = 5;  combined_disconnect(); return; }
        restarts++;
    }
    if (elapsed_us >= BLE_DWELL_US) {
        next_channel = (active_channel == 39U) ? 37U : active_channel + 1U;
        switch_result = ble_rx_isr_switch_channel(next_channel);
        if (switch_result == BLE_SWITCH_OK) {
            active_channel = next_channel;
            channel_switches++;
            channel_visits[active_channel - 37U]++;
            elapsed_us = 0;
            previous = read_time();
        } else if (switch_result == BLE_SWITCH_BUSY) {
            channel_switch_busy++;
        } else {
            channel_switch_errors++;
            restarts++;
            if (!ble_rx_isr_start(active_channel)) { diag[1] = 7;  combined_disconnect(); return; }
            elapsed_us = 0;
            previous = read_time();
        }
    }

}

void main(void)
{
    uint16_t start, timeout = 65535U;
    uint8_t result;
    EA = 0;
    rf_mode_init();
    combined_spectrum_init();
    active_channel = 37;
    if (!clock_init()) { diag_error = 1; while (1) {} }
    timer1_init();
    start = timer1_now();
    while ((uint16_t)(timer1_now() - start) < 1000U && --timeout) {}
    if (!timeout) { diag_error = 5; while (1) {} }
    combined_usb_init();
    while (1) {
        combined_usb_service();
        if (rf_mode_busy()) continue;
        if (rf_mode_current() == RF_MODE_SPECTRUM) {
            result = combined_spectrum_tick();
            if (result == 1) combined_publish();
            else if (result == 2) combined_disconnect();
        } else if (rf_mode_current() == RF_MODE_BLE) ble_tick();
    }
}
