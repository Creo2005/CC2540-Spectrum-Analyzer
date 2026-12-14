#ifndef CLOCK_H
#define CLOCK_H
#include <stdint.h>
#define F_CPU 32000000UL
uint8_t clock_init(void);
void timer1_init(void);
uint16_t timer1_now(void);
void delay_us(uint16_t us);
#endif

