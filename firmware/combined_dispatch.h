#ifndef COMBINED_DISPATCH_H
#define COMBINED_DISPATCH_H
#include <stdint.h>
#define DISPATCH_NONE 0U
#define DISPATCH_HANDLED 1U
#define DISPATCH_SPECTRUM 2U
#define DISPATCH_BLE 3U
uint8_t combined_dispatch(void);
#endif
