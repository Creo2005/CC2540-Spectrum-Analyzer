#include "cc254x_types.h"
#include "cc254x_map.h"
#include "time.h"
#include "util.h"
#include "usb.h"
#include "usb_com.h"
#include "ble_protocol_isr_v082.h"
#include "combined_rx.h"
#include "ble_queue.h"
#include "combined_usb.h"
#include "combined_spectrum.h"
#include "combined_dispatch.h"
#include "combined_protocol.h"
#include "combined_control.h"
#include "combined_rf.h"

extern volatile __xdata uint32_t channel_ok[3];
extern volatile __xdata uint32_t channel_crc[3];
extern volatile __xdata uint32_t channel_error[3];
extern volatile __xdata uint32_t channel_visits[3];
extern volatile __xdata uint32_t channel_switch_busy;
extern volatile __xdata uint32_t channel_switch_errors;

extern volatile __xdata uint8_t diag[16];
extern volatile __xdata uint8_t active_channel;
extern volatile __xdata uint32_t packets_ok, packets_crc, packets_error;
extern volatile __xdata uint32_t restarts, channel_switches;
extern volatile __xdata uint8_t queue_count, queue_high_water;
extern volatile __xdata uint32_t queue_dropped, queue_accepted;

volatile __xdata uint8_t ble_session_active;
volatile __xdata uint8_t ble_stream_enabled;
volatile __xdata uint8_t ble_tx_pending;
volatile __xdata uint32_t ble_frames_encoded;
volatile __xdata uint32_t ble_frames_submitted;
volatile __xdata uint32_t ble_invalid_packets;

static __xdata uint32_t last_rx_ms;
static uint8_t tx_is_ble;

static void put16(uint16_t pos, uint16_t v)
{
    proto_tx[pos] = (uint8_t)v;
    proto_tx[pos+1] = (uint8_t)(v >> 8);
}

static void put32(uint16_t pos, uint32_t v)
{
    put16(pos, (uint16_t)v);
    put16(pos+2, (uint16_t)(v >> 16));
}

static void update_queue_diag(void)
{
    queue_count = ble_queue_count();
    queue_high_water = ble_queue_high_water();
    queue_dropped = ble_queue_dropped();
}

static void reset_stream(void)
{
    ble_stream_enabled = 0;
    ble_queue_init();
    queue_accepted = 0;
    ble_frames_encoded = 0;
    ble_frames_submitted = 0;
    ble_invalid_packets = 0;
    update_queue_diag();
}


void combined_disconnect(void)
{
    if (!rf_mode_busy() && rf_mode_current() != RF_MODE_IDLE) {
        if (rf_mode_request(RF_MODE_IDLE) == RF_MODE_OK) combined_rf_transition();
    }
    combined_spectrum_enable(0);
    ble_stream_enabled = 0;
    while (ble_queue_count()) ble_queue_pop();
    update_queue_diag();
}

static void handle_command(void)
{
    uint8_t type = proto_rx[3], old = rf_mode_current();
    uint16_t seq = (uint16_t)proto_rx[4] | ((uint16_t)proto_rx[5] << 8);
    uint8_t route = combined_dispatch();
    if (route == DISPATCH_HANDLED || route == DISPATCH_NONE) return;
    if (combined_control_command()) {
        if (rf_mode_busy() || rf_mode_current() == RF_MODE_IDLE) {
            combined_disconnect();
        } else if (old != rf_mode_current()) {
            if (rf_mode_current() == RF_MODE_SPECTRUM) {
                diag_error = 0;
                combined_spectrum_enable(1);
            } else {
                reset_stream();
                combined_ble_begin();
                ble_stream_enabled = 1;
            }
        }
        return;
    }
    if (type == PROTO_RESET_HOLD) {
        combined_reset_hold();
        combined_reply_ack(seq, type);
    } else if (type == PROTO_GET_STATUS) {
        proto_tx[8] = diag_stage;
        proto_tx[9] = diag_error;
        proto_tx[10] = diag_rfstat;
        proto_tx[11] = scan_status;
        put32(12, scan_count);
        put32(16, scan_time_us);
        put32(20, scan_total_errors);
        put32(24, scan_valid_samples);
        proto_tx_build(PROTO_DEVICE_STATUS, seq, 20);
    } else if (type == PROTO_BLE_CHANNEL_GET_STATUS) {
        uint8_t i;
        for (i = 0; i < 3; i++) {
            put32(8 + 4*i, channel_ok[i]);
            put32(20 + 4*i, channel_crc[i]);
            put32(32 + 4*i, channel_error[i]);
            put32(44 + 4*i, channel_visits[i]);
        }
        put32(56, channel_switches);
        put32(60, channel_switch_busy);
        put32(64, channel_switch_errors);
        proto_tx_build(PROTO_BLE_CHANNEL_STATUS, seq, COMBINED_BLE_CHANNEL_STATUS_SIZE);
    } else if (type == PROTO_BLE_ISR_GET_STATUS) {
        uint8_t i;
        static __xdata uint32_t snapshot[8];
        /* Keep slow USB formatting outside the interrupt mask. */
        __critical {
            snapshot[0] = isr_rf_events;
            snapshot[1] = isr_dma_completed;
            snapshot[2] = isr_buffer_dropped;
            snapshot[3] = isr_rf_errors;
            snapshot[4] = isr_dma_timeouts;
            snapshot[5] = isr_flag_both;
            snapshot[6] = isr_sw_crc_ok;
            snapshot[7] = isr_sw_crc_bad;
        }
        for (i = 0; i < 8; i++) put32(8 + 4*i, snapshot[i]);
        proto_tx_build(PROTO_BLE_ISR_STATUS, seq, COMBINED_BLE_ISR_STATUS_SIZE);
    } else if (type == PROTO_RX_DETAIL_GET) {
        uint8_t i;
        uint32_t value;
        for (i = 0; i < RX_DETAIL_COUNT; i++) {
            __critical { value = rx_detail[i]; }
            put32(8 + 4*i, value);
        }
        proto_tx[8 + 4*RX_DETAIL_COUNT] = rx_error_bits;
        proto_tx_build(PROTO_RX_DETAIL, seq, 4*RX_DETAIL_COUNT + 1);
    } else if (type == PROTO_BLE_GET_STATUS) {
        proto_tx[8] = diag[0];
        proto_tx[9] = diag[1];
        proto_tx[10] = active_channel;
        proto_tx[11] = ble_stream_enabled;
        put32(12, packets_ok);
        put32(16, packets_crc);
        put32(20, packets_error);
        put32(24, restarts);
        put32(28, channel_switches);
        put32(32, ble_queue_dropped());
        put32(36, ble_frames_encoded);
        put32(40, ble_frames_submitted);
        put32(44, ble_invalid_packets);
        proto_tx[48] = ble_queue_count();
        proto_tx[49] = ble_queue_high_water();
        proto_tx[50] = ble_session_active;
        proto_tx[51] = BLE_QUEUE_CAPACITY;
        proto_tx_build(PROTO_BLE_STATUS, seq, 44);
    } else {
        proto_tx[8] = type;
        proto_tx[9] = 1;
        proto_tx_build(PROTO_ERROR, seq, 2);
    }
    proto_rx_reset();
}

static void publish_packet(void)
{
    const __xdata ble_packet_t *p;
    uint8_t i, n;
    uint32_t next_frame;
    if (!ble_stream_enabled || !ble_session_active) return;
    if (proto_tx_pos < proto_tx_len || proto_rx_ready || usbComRxAvailable()) return;
    p = ble_queue_peek();
    if (!p) return;
    n = p->captured_length;
    if (n < BLE_PACKET_MIN_DATA || n > BLE_PACKET_MAX_DATA || n != p->fifo_length || p->channel < 37U || p->channel > 39U) {
        ble_invalid_packets++;
        ble_queue_pop();
        update_queue_diag();
        return;
    }
    next_frame = ble_frames_encoded + 1UL;
    put32(8, next_frame);
    put32(12, ble_queue_dropped());
    proto_tx[16] = p->channel;
    proto_tx[17] = p->flags;
    put16(18, (uint16_t)p->rssi_dbm);
    proto_tx[20] = p->lle_6060_raw;
    proto_tx[21] = n;
    for (i = 0; i < n; i++) proto_tx[22+i] = p->data[i];
    if (proto_tx_build(PROTO_BLE_PACKET, (uint16_t)next_frame, BLE_PACKET_FIXED_SIZE+n)) {
        ble_frames_encoded = next_frame;
        tx_is_ble = 1;
        ble_queue_pop();
        update_queue_diag();
    }
}

void combined_usb_init(void)
{
    MEMCTR = 0;
    ble_session_active = 0;
    ble_tx_pending = 0;
    tx_is_ble = 0;
    reset_stream();
    proto_init();
    timeInit();
    usbInit();
    last_rx_ms = getMs();
}

uint8_t combined_usb_streaming(void)
{
    return ble_session_active && ble_stream_enabled;
}

void combined_usb_service(void)
{
    uint8_t budget;
    uint32_t now;
    usbComService();
    now = getMs();
    if (usbDeviceState != USB_STATE_CONFIGURED || !(usbComRxControlSignals() & 1)) {
        if (ble_session_active) {
            combined_disconnect();
            reset_stream();
            proto_init();
        }
        ble_session_active = 0;
        ble_tx_pending = 0;
        tx_is_ble = 0;
        return;
    }
    if (!ble_session_active) {
        proto_init();
        reset_stream();
        ble_session_active = 1;
        last_rx_ms = now;
    }
    if (!proto_rx_ready && (uint32_t)(now-last_rx_ms) >= 250UL) proto_rx_reset();
    budget = 32;
    while (budget-- && !proto_rx_ready && usbComRxAvailable()) {
        proto_rx_byte(usbComRxReceiveByte());
        last_rx_ms = now;
    }
    if (proto_tx_pos >= proto_tx_len) {
        if (proto_rx_ready) handle_command();
        else publish_packet();
    }
    budget = 64;
    while (budget-- && proto_tx_pos < proto_tx_len && usbComTxAvailable()) {
        usbComTxSendByte(proto_tx[proto_tx_pos++]);
    }
    if (proto_tx_pos >= proto_tx_len && tx_is_ble) {
        ble_frames_submitted++;
        tx_is_ble = 0;
    }
    ble_tx_pending = (proto_tx_pos < proto_tx_len);
}


static uint8_t encode_rssi(int16_t r)
{
    if (r == (-32767 - 1)) return 0x80;
    if (r < -127) r = -127;
    if (r > 127) r = 127;
    return (uint8_t)(int8_t)r;
}

void combined_publish(void)
{
    uint8_t i;
    if (!ble_session_active || !scan_enabled) return;
    if (proto_tx_pos < proto_tx_len || proto_rx_ready || usbComRxAvailable()) {
        scan_dropped_frames++;
        return;
    }
    put32(8, scan_count);
    put32(12, scan_time_us);
    put32(16, scan_dropped_frames);
    put16(20, 2402);
    proto_tx[22] = 2;
    proto_tx[23] = 40;
    for (i = 0; i < 40; i++) {
        proto_tx[24+i] = encode_rssi(scan_min[i]);
        proto_tx[64+i] = encode_rssi(scan_avg[i]);
        proto_tx[104+i] = encode_rssi(scan_max[i]);
        proto_tx[144+i] = encode_rssi(scan_hold[i]);
        proto_tx[184+i] = scan_error[i];
    }
    if (!proto_tx_build(PROTO_SPECTRUM_DATA, (uint16_t)scan_count, 216)) scan_dropped_frames++;
}
