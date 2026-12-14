# CC2540 Spectrum Analyzer & BLE Scanner

[Українська](README.uk.md) · [Protocol](docs/protocol.md) · [Test results](docs/validation.md) · [Releases](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases)

**Combined firmware 4.0.2 · Windows x64 · experimental**

Use one TI CC2540 USB dongle to inspect 2.4 GHz signal strength or capture legacy Bluetooth Low Energy advertisements. The desktop application uses Rust and egui. The two modes share one radio. Stop the current mode before switching.

| View | What it shows |
| --- | --- |
| Spectrum Analyzer | 40 RSSI points from 2402 to 2480 MHz in 2 MHz steps, min/mean/max, peak hold, waterfall, PNG and CSV export |
| BLE Scanner | Channels 37, 38 and 39, names, company and service IDs, type hints, RSSI history, saved names and signal changes |
| Packet History | Advertising fields, raw PDU bytes and PCAP/CSV export |
| Diagnostics | Reception, DMA, channel switching, queue and transport counters |

## Start on Windows

1. If the dongle already runs 4.0.2, leave its flash intact. Otherwise back up the full device before programming. The [Intel HEX](dist/combined402.hex) is for the CC2540. Flashing erases the existing application. Use a CC Debugger and verify the write with SmartRF Flash Programmer.
2. Extract the Windows package and start `cc2540-gui.exe`. Select the CDC port for VID 1FFB / PID 2200. The port number can change.
3. Choose a view and start scanning. Close other programs using the same port. In BLE Scanner, select an address to inspect it. **Find Device** compares fresh RSSI with a baseline. It does not measure distance.

The receiver only listens to advertisements. A connected device may stop advertising. Random addresses may change. Company IDs identify the owner of an advertising data format, and public MAC prefixes identify an address registrant. Neither guarantees the retail brand. Windows Bluetooth inventory is separate from radio observations.

## Build from source

Run from the repository root in PowerShell. Install stable Rust with MSVC, Visual Studio C++ build tools and Windows SDK for the desktop application. The firmware requires SDCC 4.6.0 with sdas8051 and packihx. Simulation uses s51 and Cargo. All paths below are relative.

```powershell
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml --bin cc2540-gui
.\firmware\build_combined.ps1
.\firmware\test_combined.ps1
```

The GUI is in `host/target/release/` by default. Firmware output goes to `build/combined402/`. The test script consumes the objects from the preceding build. Neither script programs hardware. See [validation](docs/validation.md) for optional live checks.

## Source map and rights

- `firmware/` contains the mode controller, radio engines, USB bridge, protocol and tests.
- `host/` contains the desktop UI, command-line checks, offline registries and decoders.
- `cc254x_sdcc_fork/` contains the required USB sources from [Creo2005/cc254x_sdcc](https://github.com/Creo2005/cc254x_sdcc/tree/72bbaf879ce65fad29efb3f72390bce476eac84a). Thanks to [Grapsus](https://github.com/Grapsus/cc254x_sdcc) and [Pololu](https://github.com/pololu/wixel-sdk).

Private development snapshot. No new distribution license is granted. Review the original terms for the radio images, device headers, USB code, registries and dependencies before redistribution. See [data sources](host/assets/SOURCES.txt) and [Nordic license](host/assets/Nordic-LICENSE.txt).
