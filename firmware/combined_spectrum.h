#ifndef COMBINED_SPECTRUM_H
#define COMBINED_SPECTRUM_H
#include <stdint.h>
void combined_spectrum_init(void);
extern volatile __xdata uint8_t diag_stage, diag_error, diag_rfstat, scan_status;
extern volatile __xdata uint32_t scan_count, scan_time_us, scan_total_errors, scan_valid_samples;

extern volatile __xdata uint8_t scan_enabled;
extern volatile __xdata uint32_t scan_dropped_frames;
extern volatile __xdata int16_t scan_min[40], scan_avg[40], scan_max[40], scan_hold[40];
extern volatile __xdata uint8_t scan_error[40];


extern volatile __xdata uint8_t scan_index;
void combined_reset_hold(void);
void combined_spectrum_enable(uint8_t enable);
/* 0 incomplete, 1 ready, 2 unsafe RF state */
uint8_t combined_spectrum_tick(void);
#endif
