#include "ble_regs_v08.h"
#include "combined_rx.h"
#include "ble_dma_v08.h"
#include "clock.h"

static volatile __xdata ble_packet_t rx_buffers[BLE_ISR_BUFFER_COUNT];
#define NEXT_SLOT(i) (((i) + 1U) & (BLE_ISR_BUFFER_COUNT - 1U))
#if BLE_ISR_BUFFER_COUNT & (BLE_ISR_BUFFER_COUNT - 1U)
#error RX ring requires a power of two
#endif
volatile __xdata uint32_t rx_detail[RX_DETAIL_COUNT];
volatile __xdata uint8_t rx_error_bits;
static volatile __xdata uint8_t rx_state[BLE_ISR_BUFFER_COUNT];
static volatile __data uint8_t dma_index;
static volatile __data uint8_t rx_channel;
static volatile __data uint8_t rx_running;
static volatile __data uint8_t recovery_pending;
static volatile __data uint8_t read_index;
static volatile __data uint8_t write_index;
static volatile __xdata uint8_t dma_descriptor[8];
static volatile __xdata uint16_t dma_started;

volatile __xdata uint32_t isr_rf_events;
volatile __xdata uint32_t isr_dma_completed;
volatile __xdata uint32_t isr_buffer_dropped;
volatile __xdata uint32_t isr_rf_errors;
volatile __xdata uint32_t isr_dma_timeouts;
volatile __xdata uint32_t isr_flag_both;
volatile __xdata uint32_t isr_sw_crc_ok;
volatile __xdata uint32_t isr_sw_crc_bad;

void ble_rx_isr_init(void)
{
    uint8_t i;
    uint16_t address;
    uint8_t saved_ea = EA;
    EA = 0;
    IEN2 &= 0xFEU;
    RFERRIE = 0;
    DMAIE = 0;
    RFIRQM0 = 0;
    RFIRQM1 = 0;
    RFERRM = 0;
    DMAARM = 0x81U;
    DMAIRQ = 0xFEU;
    DMAIF = 0;
    RFIRQF0 = 0;
    RFIRQF1 = 0;
    RFERRF = 0;
    S1CON &= 0xFCU;
    RFERRIF = 0;
    for (i = 0; i < BLE_ISR_BUFFER_COUNT; i++) rx_state[i] = BLE_ISR_FREE;
    dma_index = BLE_ISR_NO_BUFFER;
    rx_channel = 37;
    rx_running = 0;
    recovery_pending = 0;
    read_index = 0;
    write_index = 0;
    dma_started = 0;
    for (i = 0; i < RX_DETAIL_COUNT; i++) rx_detail[i] = 0;
    rx_error_bits = 0;
    isr_rf_events = 0;
    isr_dma_completed = 0;
    isr_buffer_dropped = 0;
    isr_rf_errors = 0;
    isr_dma_timeouts = 0;
    isr_flag_both = 0;
    isr_sw_crc_ok = 0;
    isr_sw_crc_bad = 0;
    dma_descriptor[0] = 0x70U;
    dma_descriptor[1] = 0xD9U;
    dma_descriptor[2] = 0;
    dma_descriptor[3] = 0;
    dma_descriptor[4] = 0;
    dma_descriptor[5] = 0;
    dma_descriptor[6] = 0x20U;
    dma_descriptor[7] = 0x1AU;
    address = (uint16_t)&dma_descriptor[0];
    DMA0CFGH = (uint8_t)(address >> 8);
    DMA0CFGL = (uint8_t)address;
    EA = saved_ea;
}

void ble_rf_isr(void) __interrupt(16)
{
    uint8_t flags, idx, length, available, i;
    uint16_t address;
    flags = RFIRQF1;
    RFIRQF1 = (uint8_t)~(flags & 0x05U);
    RFIRQF0 = 0;
    S1CON &= 0xFCU;
    if (!rx_running || recovery_pending || !(flags & 0x05U)) return;
    isr_rf_events++;
    if ((flags & 0x05U) == 0x05U) isr_flag_both++;
    if (dma_index != BLE_ISR_NO_BUFFER) {
        rx_detail[RX_DMA_BUSY]++;
        isr_buffer_dropped++;
        recovery_pending = 1;
        return;
    }
    idx = write_index;
    if (rx_state[idx] != BLE_ISR_FREE) {
        rx_detail[RX_RING_FULL]++;
        isr_buffer_dropped++;
        recovery_pending = 1;
        return;
    }
    if (!(RFFSTATUS & RF_RXAVAIL)) {
        rx_detail[RX_EMPTY_FIRST]++;
        isr_rf_errors++;
        recovery_pending = 1;
        return;
    }
    available = RFRXFLEN;
    rx_buffers[idx].data[0] = RFD;
    if (!(RFFSTATUS & 0x08U)) {
        rx_detail[RX_EMPTY_SECOND]++;
        isr_rf_errors++;
        recovery_pending = 1;
        return;
    }
    rx_buffers[idx].data[1] = RFD;
    length = rx_buffers[idx].data[1] & 0x3FU;
    rx_buffers[idx].channel = rx_channel;
    rx_buffers[idx].flags = flags;
    rx_buffers[idx].rssi_raw = RSSI;
    rx_buffers[idx].lle_6060_raw = BLE_RSSI_RAW;
    rx_buffers[idx].rssi_dbm = (int16_t)rx_buffers[idx].lle_6060_raw - 94;
    rx_buffers[idx].fifo_length = length + 5U;
    rx_buffers[idx].captured_length = 0;
    /* Damaged headers cannot be trusted as a DMA transfer count.
       Only use block DMA for a matching hardware length and RXOK.
       A complete RXNOK still gets independent software CRC verification. */
    if ((flags & RF_RXNOK) || available != length + 5U) {
        rx_detail[RX_GUARDED]++;
        for (i = 2; i < length + 5U; i++) {
            if (!(RFFSTATUS & RF_RXAVAIL)) {
                rx_detail[RX_SHORT]++;
                RFST = RF_FIFO_DEALLOC_RX;
                return;
            }
            rx_buffers[idx].data[i] = RFD;
        }
        RFST = RF_FIFO_DEALLOC_RX;
        rx_buffers[idx].captured_length = i;
        rx_state[idx] = BLE_ISR_READY;
        write_index = NEXT_SLOT(idx);
        return;
    }
    address = (uint16_t)&rx_buffers[idx].data[2];
    dma_descriptor[2] = (uint8_t)(address >> 8);
    dma_descriptor[3] = (uint8_t)address;
    dma_descriptor[4] = 0;
    dma_descriptor[5] = length + 3U;
    DMAIRQ = 0xFEU;
    DMAIF = 0;
    dma_index = idx;
    rx_state[idx] = BLE_ISR_DMA;
    dma_started = T1CNTL;
    dma_started |= ((uint16_t)T1CNTH << 8);
    DMAARM = 0x01U;
    __asm
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
    __endasm;
    DMAREQ = 0x01U;
}

void ble_dma_isr(void) __interrupt(8)
{
    uint8_t idx;
    DMAIF = 0;
    if (!(DMAIRQ & 0x01U)) return;
    DMAIRQ = 0xFEU;
    idx = dma_index;
    if (idx >= BLE_ISR_BUFFER_COUNT) return;
    isr_dma_completed++;
    if (recovery_pending || RFERRF || !rx_running) {
        rx_detail[RX_DMA_ABORT]++;
        rx_error_bits |= RFERRF;
        isr_buffer_dropped++;
        rx_state[idx] = BLE_ISR_FREE;
        dma_index = BLE_ISR_NO_BUFFER;
        recovery_pending = 1;
        return;
    }
    RFST = 0x82U;
    rx_buffers[idx].captured_length = rx_buffers[idx].fifo_length;
    rx_state[idx] = BLE_ISR_READY;
    write_index = NEXT_SLOT(idx);
    dma_index = BLE_ISR_NO_BUFFER;
}

void ble_rferr_isr(void) __interrupt(0)
{
    rx_error_bits |= RFERRF;
    rx_detail[RX_RF_IRQ]++;
    isr_rf_errors++;
    recovery_pending = 1;
    IEN2 &= 0xFEU;
    RFERRIE = 0;
    RFERRF = 0;
    RFERRIF = 0;
}

uint8_t ble_rx_isr_stop(void)
{
    uint8_t i, result;
    uint8_t saved_ea = EA;
    EA = 0;
    rx_running = 0;
    IEN2 &= 0xFEU;
    RFERRIE = 0;
    DMAIE = 0;
    RFIRQM0 = 0;
    RFIRQM1 = 0;
    RFERRM = 0;
    DMAARM = 0x81U;
    DMAIRQ = 0xFEU;
    DMAIF = 0;
    result = ble_radio_stop();
    RFIRQF0 = 0;
    RFIRQF1 = 0;
    RFERRF = 0;
    S1CON &= 0xFCU;
    RFERRIF = 0;
    for (i = 0; i < BLE_ISR_BUFFER_COUNT; i++) {
        if (rx_state[i] != BLE_ISR_FREE) {
            rx_detail[RX_STOP_DISCARD]++;
            isr_buffer_dropped++;
        }
        rx_state[i] = BLE_ISR_FREE;
    }
    dma_index = BLE_ISR_NO_BUFFER;
    read_index = write_index = 0;
    recovery_pending = 0;
    EA = saved_ea;
    return result;
}

uint8_t ble_rx_isr_start(uint8_t channel)
{
    if (channel < 37U || channel > 39U) return 0;
    if (!ble_rx_isr_stop()) return 0;
    if (!ble_radio_set_channel(channel)) return 0;
    EA = 0;
    rx_channel = channel;
    IP0 = 0;
    IP1 = 0;
    RFIRQM0 = 0;
    RFIRQM1 = 0x05U;
    RFERRM = 0x7FU;
    RFERRIF = 0;
    S1CON &= 0xFCU;
    DMAIF = 0;
    DMAIE = 1;
    RFERRIE = 1;
    IEN2 |= 0x01U;
    rx_running = 1;
    if (!ble_radio_start()) {
        ble_rx_isr_stop();
        EA = 1;
        return 0;
    }
    EA = 1;
    return 1;
}

/* Reflected BLE polynomial 0xDA6000, one byte per iteration. */
static const __code uint32_t crc_table[256] = {
    0x000000UL, 0x01B4C0UL, 0x036980UL, 0x02DD40UL, 0x06D300UL, 0x0767C0UL, 0x05BA80UL, 0x040E40UL,
    0x0DA600UL, 0x0C12C0UL, 0x0ECF80UL, 0x0F7B40UL, 0x0B7500UL, 0x0AC1C0UL, 0x081C80UL, 0x09A840UL,
    0x1B4C00UL, 0x1AF8C0UL, 0x182580UL, 0x199140UL, 0x1D9F00UL, 0x1C2BC0UL, 0x1EF680UL, 0x1F4240UL,
    0x16EA00UL, 0x175EC0UL, 0x158380UL, 0x143740UL, 0x103900UL, 0x118DC0UL, 0x135080UL, 0x12E440UL,
    0x369800UL, 0x372CC0UL, 0x35F180UL, 0x344540UL, 0x304B00UL, 0x31FFC0UL, 0x332280UL, 0x329640UL,
    0x3B3E00UL, 0x3A8AC0UL, 0x385780UL, 0x39E340UL, 0x3DED00UL, 0x3C59C0UL, 0x3E8480UL, 0x3F3040UL,
    0x2DD400UL, 0x2C60C0UL, 0x2EBD80UL, 0x2F0940UL, 0x2B0700UL, 0x2AB3C0UL, 0x286E80UL, 0x29DA40UL,
    0x207200UL, 0x21C6C0UL, 0x231B80UL, 0x22AF40UL, 0x26A100UL, 0x2715C0UL, 0x25C880UL, 0x247C40UL,
    0x6D3000UL, 0x6C84C0UL, 0x6E5980UL, 0x6FED40UL, 0x6BE300UL, 0x6A57C0UL, 0x688A80UL, 0x693E40UL,
    0x609600UL, 0x6122C0UL, 0x63FF80UL, 0x624B40UL, 0x664500UL, 0x67F1C0UL, 0x652C80UL, 0x649840UL,
    0x767C00UL, 0x77C8C0UL, 0x751580UL, 0x74A140UL, 0x70AF00UL, 0x711BC0UL, 0x73C680UL, 0x727240UL,
    0x7BDA00UL, 0x7A6EC0UL, 0x78B380UL, 0x790740UL, 0x7D0900UL, 0x7CBDC0UL, 0x7E6080UL, 0x7FD440UL,
    0x5BA800UL, 0x5A1CC0UL, 0x58C180UL, 0x597540UL, 0x5D7B00UL, 0x5CCFC0UL, 0x5E1280UL, 0x5FA640UL,
    0x560E00UL, 0x57BAC0UL, 0x556780UL, 0x54D340UL, 0x50DD00UL, 0x5169C0UL, 0x53B480UL, 0x520040UL,
    0x40E400UL, 0x4150C0UL, 0x438D80UL, 0x423940UL, 0x463700UL, 0x4783C0UL, 0x455E80UL, 0x44EA40UL,
    0x4D4200UL, 0x4CF6C0UL, 0x4E2B80UL, 0x4F9F40UL, 0x4B9100UL, 0x4A25C0UL, 0x48F880UL, 0x494C40UL,
    0xDA6000UL, 0xDBD4C0UL, 0xD90980UL, 0xD8BD40UL, 0xDCB300UL, 0xDD07C0UL, 0xDFDA80UL, 0xDE6E40UL,
    0xD7C600UL, 0xD672C0UL, 0xD4AF80UL, 0xD51B40UL, 0xD11500UL, 0xD0A1C0UL, 0xD27C80UL, 0xD3C840UL,
    0xC12C00UL, 0xC098C0UL, 0xC24580UL, 0xC3F140UL, 0xC7FF00UL, 0xC64BC0UL, 0xC49680UL, 0xC52240UL,
    0xCC8A00UL, 0xCD3EC0UL, 0xCFE380UL, 0xCE5740UL, 0xCA5900UL, 0xCBEDC0UL, 0xC93080UL, 0xC88440UL,
    0xECF800UL, 0xED4CC0UL, 0xEF9180UL, 0xEE2540UL, 0xEA2B00UL, 0xEB9FC0UL, 0xE94280UL, 0xE8F640UL,
    0xE15E00UL, 0xE0EAC0UL, 0xE23780UL, 0xE38340UL, 0xE78D00UL, 0xE639C0UL, 0xE4E480UL, 0xE55040UL,
    0xF7B400UL, 0xF600C0UL, 0xF4DD80UL, 0xF56940UL, 0xF16700UL, 0xF0D3C0UL, 0xF20E80UL, 0xF3BA40UL,
    0xFA1200UL, 0xFBA6C0UL, 0xF97B80UL, 0xF8CF40UL, 0xFCC100UL, 0xFD75C0UL, 0xFFA880UL, 0xFE1C40UL,
    0xB75000UL, 0xB6E4C0UL, 0xB43980UL, 0xB58D40UL, 0xB18300UL, 0xB037C0UL, 0xB2EA80UL, 0xB35E40UL,
    0xBAF600UL, 0xBB42C0UL, 0xB99F80UL, 0xB82B40UL, 0xBC2500UL, 0xBD91C0UL, 0xBF4C80UL, 0xBEF840UL,
    0xAC1C00UL, 0xADA8C0UL, 0xAF7580UL, 0xAEC140UL, 0xAACF00UL, 0xAB7BC0UL, 0xA9A680UL, 0xA81240UL,
    0xA1BA00UL, 0xA00EC0UL, 0xA2D380UL, 0xA36740UL, 0xA76900UL, 0xA6DDC0UL, 0xA40080UL, 0xA5B440UL,
    0x81C800UL, 0x807CC0UL, 0x82A180UL, 0x831540UL, 0x871B00UL, 0x86AFC0UL, 0x847280UL, 0x85C640UL,
    0x8C6E00UL, 0x8DDAC0UL, 0x8F0780UL, 0x8EB340UL, 0x8ABD00UL, 0x8B09C0UL, 0x89D480UL, 0x886040UL,
    0x9A8400UL, 0x9B30C0UL, 0x99ED80UL, 0x985940UL, 0x9C5700UL, 0x9DE3C0UL, 0x9F3E80UL, 0x9E8A40UL,
    0x972200UL, 0x9696C0UL, 0x944B80UL, 0x95FF40UL, 0x91F100UL, 0x9045C0UL, 0x929880UL, 0x932C40UL,
};

static uint8_t isr_check_crc24(__xdata uint8_t *data, uint8_t n)
{
    uint32_t crc = 0xAAAAAAUL;
    uint32_t received;
    uint8_t i;
    if (n < 5U || n > BLE_FIFO_MAX) return 0;
    for (i = 0; i < n - 3U; i++)
        crc = (crc >> 8) ^ crc_table[(uint8_t)crc ^ data[i]];
    received = (uint32_t)data[n-3U] | ((uint32_t)data[n-2U] << 8) | ((uint32_t)data[n-1U] << 16);
    return crc == received;
}

uint8_t ble_rx_isr_poll(__xdata ble_packet_t *packet)
{
    uint8_t idx, i, saved_ea, size;
    saved_ea = EA;
    EA = 0;
    idx = read_index;
    if (rx_state[idx] != BLE_ISR_READY) {
        EA = saved_ea;
        return 0;
    }
    rx_state[idx] = BLE_ISR_READING;
    EA = saved_ea;
    size = sizeof(ble_packet_t) - BLE_FIFO_MAX + rx_buffers[idx].captured_length;
    for (i = 0; i < size; i++) {
        ((__xdata uint8_t *)packet)[i] = ((volatile __xdata uint8_t *)&rx_buffers[idx])[i];
    }
    EA = 0;
    rx_state[idx] = BLE_ISR_FREE;
    read_index = NEXT_SLOT(idx);
    EA = saved_ea;
    /* Only captured_length bytes are serialized. */
    if (isr_check_crc24(packet->data, packet->captured_length)) {
        isr_sw_crc_ok++;
        return 1;
    }
    isr_sw_crc_bad++;
    return 2;
}

void ble_rx_isr_service(void)
{
    uint8_t saved_ea, recover, channel;
    uint16_t now;
    saved_ea = EA;
    EA = 0;
    if (!recovery_pending && rx_running && dma_index != BLE_ISR_NO_BUFFER) {
        now = timer1_now();
        if ((uint16_t)(now - dma_started) >= 2000U) {
            isr_dma_timeouts++;
            recovery_pending = 1;
        }
    }
    /* No new DMA is admitted during recovery. Drain completed slots before
       restarting the radio, including when a later DMA failed. */
    recover = recovery_pending && rx_state[read_index] != BLE_ISR_READY;
    if (recovery_pending) IEN2 &= 0xFEU;
    channel = rx_channel;
    EA = saved_ea;
    if (recover) {
        rx_detail[RX_RECOVERY]++;
        if (!ble_rx_isr_start(channel)) {
            EA = 0;
            recovery_pending = 1;
            EA = saved_ea;
        }
    }
}

uint8_t ble_rx_isr_can_switch(void)
{
    uint8_t ready;
    uint8_t saved_ea = EA;
    EA = 0;
    ready = rx_running && !recovery_pending && (dma_index == BLE_ISR_NO_BUFFER) && (rx_state[read_index] == BLE_ISR_FREE) && !(RFIRQF1 & 0x05U) && !RFERRF;
    EA = saved_ea;
    return ready;
}


uint8_t ble_rx_isr_switch_channel(uint8_t channel)
{
    uint8_t saved_ea = EA;
    if (channel < 37U || channel > 39U) return BLE_SWITCH_ERROR;
    EA = 0;
    if (!ble_rx_isr_can_switch()) {
        EA = saved_ea;
        return BLE_SWITCH_BUSY;
    }
    if (!ble_rx_isr_stop()) {
        EA = saved_ea;
        return BLE_SWITCH_ERROR;
    }
    EA = saved_ea;
    if (!ble_rx_isr_start(channel)) {
        EA = saved_ea;
        return BLE_SWITCH_ERROR;
    }
    EA = saved_ea;
    return BLE_SWITCH_OK;
}
