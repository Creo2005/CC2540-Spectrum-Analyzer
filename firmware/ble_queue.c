#include "ble_queue.h"

static __xdata ble_packet_t queue[BLE_QUEUE_CAPACITY];
static __data uint8_t head;
static __data uint8_t tail;
static __data uint8_t count;
static __data uint8_t high_water;
static __xdata uint32_t dropped;

void ble_queue_init(void)
{
    head = 0;
    tail = 0;
    count = 0;
    high_water = 0;
    dropped = 0;
}

uint8_t ble_queue_push(const __xdata ble_packet_t *packet)
{
    uint8_t i;
    __xdata uint8_t *dst;
    const __xdata uint8_t *src;
    if (count >= BLE_QUEUE_CAPACITY) {
        dropped++;
        return 0;
    }
    dst = (__xdata uint8_t *)&queue[head];
    src = (const __xdata uint8_t *)packet;
    for (i = 0; i < sizeof(ble_packet_t); i++) dst[i] = src[i];
    head = (head + 1U) & (BLE_QUEUE_CAPACITY - 1U);
    count++;
    if (count > high_water) high_water = count;
    return 1;
}

const __xdata ble_packet_t *ble_queue_peek(void)
{
    if (count == 0) return 0;
    return &queue[tail];
}

void ble_queue_pop(void)
{
    if (count == 0) return;
    tail = (tail + 1U) & (BLE_QUEUE_CAPACITY - 1U);
    count--;
}

uint8_t ble_queue_count(void)
{
    return count;
}

uint32_t ble_queue_dropped(void)
{
    return dropped;
}

uint8_t ble_queue_high_water(void)
{
    return high_water;
}
