#ifndef COMBINED_ROUTER_H
#define COMBINED_ROUTER_H
#include <stdint.h>
uint8_t combined_command_mode(uint8_t command);
uint8_t combined_start_allowed(uint8_t mode);
uint8_t combined_stop_allowed(uint8_t mode);
#endif
