# Combined 4.0.2 validation

Hardware results are observations from one CC2540 dongle. They are not throughput guarantees.

| Check | Result |
| --- | --- |
| Clean SDCC build | mcs51 medium, flash 23,669 / 32,768 bytes, PDATA 105 bytes, XDATA 4,832 additional bytes, 196 bytes available for stack |
| Firmware identity | SHA256 `3AC0998727D0D1894A69E08572B76964D426040EC30E98A43B336ED40EC9AA1B` |
| s51 | Mode, protocol, routing, dispatch, receive ring, spectrum and wire tests returned 00 A5 |
| Host | 227 library and 4 GUI tests passed. Rust decoded simulated BLE and spectrum frames |
| Spectrum | 10 passes over 40 points, 109.629–109.930 ms per pass |
| BLE hardware check | 1,902 packets in 30 s, 326 rejected CRCs, 10 short packets, zero RF errors, DMA aborts and ring drops |
| Independent Rust live check | 1,931 packets in 30 s. All delivered packets passed CRC24. Zero USB CRC errors, sequence gaps and queue drops |

The simulations substitute some hardware operations. The device tests exercised switching, conflicting START requests and STOP. The smoke test was subsequently tightened to reject nonzero loss counters. Long-duration load, stack high-water measurement, cold starts and full GUI export regression remain open. The legacy USB sources emit SDCC warnings 283, 356 and 357.

## Optional hardware tests

Close the GUI first. Use the actual COM port in place of COM3. The Python check requires pyserial and a radio environment with advertisements on all three channels. These commands start and stop reception without flashing the dongle.

```powershell
python firmware/combined_smoke.py COM3
cargo run --locked --manifest-path host/Cargo.toml --bin ble_live_test -- COM3
```

## Changes since 4.0.0

- 4.0.1 expanded the ring to eight slots, preserved completed frames before recovery and introduced table-driven CRC24 and loss diagnostics.
- 4.0.2 checks the hardware length before block DMA. Suspect frames are read byte by byte with FIFO availability checks. Incomplete frames are counted separately. DMA completions therefore cover only part of the traffic.
- The Windows host includes offline vendor lookups, device type hints, known devices, clipboard support, signal comparison and a separate Windows Bluetooth inventory.
