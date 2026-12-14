#include "ble_regs_v08.h"
#include "combined_rx.h"
#include "combined_rf.h"
#include "radio.h"
#include "combined_mode.h"

/* Restore settings not programmed by the other engine. */
static __xdata uint8_t saved_bsp, saved_mdm, saved_power, saved_t2, owner;

uint8_t combined_rf_stop(void)
{
    uint8_t result;
    uint8_t saved_ea = EA;
    EA = 0;
    result = ble_rx_isr_stop();
    if (RFST != 0 || (RFSTAT & 0x01U)) result = 0;
    if (result) {
        RFST = RF_FIFO_RESET_BOTH;
        {
            uint16_t timeout = 65535U;
            while (RFST && --timeout) {}
            if (RFST || (RFSTAT & RADIO_RX_ACTIVE)) result = 0;
        }
        if (result) {
            if (owner == RF_MODE_SPECTRUM) {
                BSP_MODE = saved_bsp;
                MDMCTRL0 = saved_mdm;
                TXPOWER = saved_power;
            } else if (owner == RF_MODE_BLE) T2EVTCFG = saved_t2;
            owner = RF_MODE_IDLE;
        }
        RFIRQF0 = 0;
        RFIRQF1 = 0;
        RFERRF = 0;
        S1CON &= 0xFCU;
        RFERRIF = 0;
    }
    EA = saved_ea;
    return result;
}


uint8_t combined_rf_init_spectrum(void)
{
    uint8_t result;
    uint8_t saved_ea = EA;
    EA = 0;
    saved_bsp = BSP_MODE;
    saved_mdm = MDMCTRL0;
    saved_power = TXPOWER;
    owner = RF_MODE_SPECTRUM;
    result = radio_init();
    radio_rx_stop();
    if (RFST != 0 || (RFSTAT & RADIO_RX_ACTIVE)) result = 0;
    EA = saved_ea;
    return result;
}

uint8_t combined_rf_init_ble(void)
{
    uint8_t result;
    uint8_t saved_ea = EA;
    EA = 0;
    saved_t2 = T2EVTCFG;
    owner = RF_MODE_BLE;
    result = ble_radio_init();
    if (result) {
        ble_rx_isr_init();
        result = ble_radio_stop();
    }
    EA = saved_ea;
    return result;
}


uint8_t combined_rf_transition(void)
{
    uint8_t target, result;
    if (!rf_mode_busy()) return rf_mode_error();
    if (rf_mode_error() != RF_MODE_OK) return rf_mode_error();
    target = rf_mode_requested();
    /* Avoid issuing a strobe before the first RFPM load on a cold, idle radio. */
    if ((rf_mode_current() != RF_MODE_IDLE || RFST || (RFSTAT & RADIO_RX_ACTIVE))
        && !combined_rf_stop()) {
        rf_mode_fail(RF_MODE_ERR_STOP, 0);
        return RF_MODE_ERR_STOP;
    }
    switch (target) {
    case RF_MODE_IDLE:
        result = 1;
        break;
    case RF_MODE_SPECTRUM:
        result = combined_rf_init_spectrum();
        break;
    case RF_MODE_BLE:
        result = combined_rf_init_ble();
        if (result) result = ble_rx_isr_start(37U);
        break;
    default:
        rf_mode_fail(RF_MODE_ERR_INVALID, 1);
        return RF_MODE_ERR_INVALID;
    }
    if (!result) {
        if (!combined_rf_stop()) {
            rf_mode_fail(RF_MODE_ERR_STOP, 0);
            return RF_MODE_ERR_STOP;
        }
        rf_mode_fail(RF_MODE_ERR_INIT, 1);
        return RF_MODE_ERR_INIT;
    }
    rf_mode_complete();
    return RF_MODE_OK;
}
