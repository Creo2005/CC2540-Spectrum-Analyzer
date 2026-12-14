#include <stdint.h>
#include "cc2540.h"
#include "radio.h"
#include "clock.h"
#include "combined_mode.h"
#include "combined_spectrum.h"

void rf_delay_us(uint16_t us);

volatile __xdata uint8_t diag_stage;
volatile __xdata uint8_t diag_error;
volatile __xdata uint8_t diag_rfstat;
static __xdata uint32_t sweep_us;
volatile __xdata uint32_t scan_count;
volatile __xdata uint8_t scan_index;
volatile __xdata uint8_t scan_status;
volatile __xdata int16_t scan_min[40];
volatile __xdata int16_t scan_avg[40];
volatile __xdata int16_t scan_max[40];
volatile __xdata uint8_t scan_error[40];

volatile __xdata uint32_t scan_time_us;
volatile __xdata uint32_t scan_total_errors;
volatile __xdata uint32_t scan_valid_samples;
volatile __xdata int16_t scan_hold[40];

volatile __xdata uint8_t scan_enabled;

volatile __xdata uint32_t scan_dropped_frames;

void combined_reset_hold(void)
{
    uint8_t i;
    for (i = 0; i < 40; i++) scan_hold[i] = RADIO_RSSI_INVALID;

}


void combined_spectrum_init(void)
{
    uint8_t i;
    diag_stage = 6;
    diag_error = 0;
    diag_rfstat = RFSTAT;
    scan_count = 0;
    scan_time_us = 0;
    scan_total_errors = 0;
    scan_valid_samples = 0;
    scan_status = 0;
    scan_enabled = 0;

    scan_dropped_frames = 0;
    scan_index = 0;
    for (i = 0; i < 40U; i++) {
        scan_min[i] = RADIO_RSSI_INVALID;
        scan_avg[i] = RADIO_RSSI_INVALID;
        scan_max[i] = RADIO_RSSI_INVALID;
        scan_error[i] = 0xFFU;
    }
    combined_reset_hold();
}

void combined_spectrum_enable(uint8_t enable)
{
    scan_enabled = enable;
    scan_index = scan_status = 0;
    diag_rfstat = RFSTAT;
}

uint8_t combined_spectrum_tick(void)
{
    uint8_t n, valid = 0, err = 0;
    uint16_t freq;
    int16_t r, mn = 32767, mx = -32768, sum = 0;
    uint16_t channel_start;
    if (!scan_enabled || rf_mode_busy() || rf_mode_current() != RF_MODE_SPECTRUM) return 0;
    if (scan_index == 40U) scan_index = 0;
    if (!scan_index) sweep_us = 0;
    freq = 2402U + 2U * scan_index;
    scan_status = 1;

    channel_start = timer1_now();
    if (RFST != 0 || (RFSTAT & RADIO_RX_ACTIVE)) err = 2;
    else if (!radio_set_frequency(freq)) err = 1;
    else if ((RFSTAT & RADIO_RX_ACTIVE) || RFST != 0) err = 2;
    else {
        radio_rx_start();
        if (!radio_wait_lock()) err = 3;
        else {
            rf_delay_us(200);
            for (n = 0; n < 10; n++) {
                rf_delay_us(200);
                r = radio_read_rssi();
                if (r == RADIO_RSSI_INVALID) continue;
                if (r < mn) mn = r;
                if (r > mx) mx = r;
                sum += r;
                valid++;
                scan_valid_samples++;
            }
            if (!valid) err = 4;
        }
    }
    /* End even a failed lock attempt before yielding to USB. */
    radio_rx_stop();
    if (RFST || (RFSTAT & RADIO_RX_ACTIVE)) err = 2;
    if (!err && valid) {
        scan_min[scan_index] = mn;
        scan_avg[scan_index] = sum / valid;
        scan_max[scan_index] = mx;
        if (mx > scan_hold[scan_index]) scan_hold[scan_index] = mx;
    } else {
        scan_min[scan_index] = scan_avg[scan_index] = scan_max[scan_index] = RADIO_RSSI_INVALID;
    }
    scan_error[scan_index] = err;
    if (err) scan_total_errors++;
    diag_rfstat = RFSTAT;
    sweep_us += (uint16_t)(timer1_now() - channel_start);

    if (err == 2) {
        diag_error = 2;
        return 2;
    }
    if (++scan_index < 40U) return 0;
    scan_time_us = sweep_us;
    scan_count++;
    scan_status = 2;
    return 1;
}
