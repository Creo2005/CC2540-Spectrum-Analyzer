#include <stdint.h>
uint8_t rf_mode_selftest(void);
volatile __xdata __at (0x0100) uint8_t test_result;
volatile __xdata __at (0x0101) uint8_t test_done;
void main(void)
{
    test_done = 0;
    test_result = 0xFF;
    test_result = rf_mode_selftest();
    test_done = 0xA5;
    while (1) {}
}
