#ifndef COMBINED_USB_H
#define COMBINED_USB_H

#include <stdint.h>

void combined_usb_init(void);
void combined_usb_service(void);
uint8_t combined_usb_streaming(void);

void combined_publish(void);
void combined_disconnect(void);
void combined_ble_begin(void);
#endif
