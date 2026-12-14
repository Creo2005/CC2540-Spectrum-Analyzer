#include "cc2540.h"
#include "combined_spectrum.h"
#include "combined_mode.h"
#include "radio.h"

volatile __xdata __at(0x0100) uint8_t test_result;
volatile __xdata __at(0x0101) uint8_t test_done;
static uint16_t ticks, frequency;
static uint8_t fault, stops, sample;
uint16_t timer1_now(void) { return ticks; }
void rf_delay_us(uint16_t us) { ticks += us; }
uint8_t radio_set_frequency(uint16_t f) { frequency = f; return fault != 1; }
void radio_rx_start(void) { RFSTAT = 1; sample = 0; }
void radio_rx_stop(void) { if (fault != 2) RFSTAT = 0; stops++; }
uint8_t radio_wait_lock(void) { return fault != 3; }
int16_t radio_read_rssi(void)
{
    if (fault == 4 || !sample++) return RADIO_RSSI_INVALID;
    return (int16_t)sample - 80;
}
static uint8_t selftest(void)
{
    uint8_t i;
    RFST = RFSTAT = 0;
    ticks = 65500U;
    rf_mode_init();
    combined_spectrum_init();
    if (combined_spectrum_tick() || stops || scan_index) return 1;
    rf_mode_request(RF_MODE_SPECTRUM);
    rf_mode_complete();
    combined_spectrum_enable(1);
    for (i = 0; i < 40; i++) {
        if (combined_spectrum_tick() != (i == 39)) return 2;
        if (frequency != 2402U + 2U*i || RFSTAT || stops != i+1) return 3;
        if (scan_min[i] != -78 || scan_avg[i] != -74 || scan_max[i] != -70) return 4;
    }
    if (scan_count != 1 || scan_time_us != 88000UL || scan_valid_samples != 360) return 5;
    if (combined_spectrum_tick() || frequency != 2402 || scan_index != 1) return 6;
    fault = 4;
    if (combined_spectrum_tick() || scan_error[1] != 4 || scan_hold[1] != -70 || scan_avg[1] != RADIO_RSSI_INVALID) return 7;
    combined_reset_hold();
    if (scan_hold[1] != RADIO_RSSI_INVALID) return 8;
    fault = 3;
    if (combined_spectrum_tick() || RFSTAT || scan_error[2] != 3) return 9;
    fault = 1;
    if (combined_spectrum_tick() || scan_error[3] != 1 || scan_total_errors != 3) return 10;
    combined_spectrum_enable(0);
    if (combined_spectrum_tick() || scan_index || scan_count != 1) return 11;
    combined_spectrum_enable(1);
    fault = 2;
    if (combined_spectrum_tick() != 2 || scan_error[0] != 2 || scan_index) return 12;
    return 0;
}
void main(void)
{
    test_done = 0;
    test_result = selftest();
    test_done = 0xA5;
    while (1) {}
}
