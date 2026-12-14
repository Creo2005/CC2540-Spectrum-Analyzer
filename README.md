# CC2540 Spectrum Analyzer & BLE Scanner

[English](README.md) · [Українська](README.uk.md)

[![CI](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/actions/workflows/ci.yml) [![v4.0.2 Pre-release](https://img.shields.io/badge/v4.0.2-Pre--release-orange)](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/tag/v4.0.2) ![Windows x64](https://img.shields.io/badge/Windows_10%2F11-x64-blue)

Turn a TI CC2540 USB dongle into a 2.4 GHz signal monitor and a passive Bluetooth Low Energy scanner. Use the graph to spot busy frequencies or inspect the advertisements nearby devices choose to send.

**[Download the complete Windows package](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/download/v4.0.2/CC2540-Complete-v4.0.2-Windows-x64.zip)** · [All downloads and checksums](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/tag/v4.0.2)

Windows 10/11 x64 is the target platform. Other operating systems are untested. This pre-release has passed short hardware checks. Extended validation is pending. No compiler, Git or programming experience is needed for the ready-made package.

## Your first scan

1. Extract the complete ZIP to a folder. Start with the [illustrated setup guide](docs/installation.en.md).
2. A stock dongle needs a CC Debugger for the first installation. Back up its original contents before erasing anything. Skip programming if the dongle already runs Combined 4.0.2.
3. Connect the programmed dongle by USB, run `cc2540-gui.exe`, select its COM port and press **START**. Press **STOP** before switching between spectrum and BLE. Only one mode can use the radio at a time.

![Spectrum Analyzer](docs/images/gui/spectrum.png)

| View | What you can do |
| --- | --- |
| Spectrum Analyzer | Compare 40 RSSI points from 2402 to 2480 MHz at 2 MHz intervals. View MIN, AVG, MAX, MAX HOLD and a waterfall. Export PNG and CSV. |
| BLE Scanner | Receive legacy advertisements on channels 37, 38 and 39. Filter devices, save names, inspect signal history and compare RSSI changes. |
| Packet History | Inspect decoded fields and bytes. Export PCAP for Wireshark or CSV for spreadsheets. |
| Diagnostics | Compare channel counts, radio errors, DMA transfers and USB queue statistics. |

## Hardware

| CC2540F256 USB dongle | CC Debugger connection |
| --- | --- |
| ![CC2540 USB dongle](docs/images/hardware/dongle.jpg) | ![CC Debugger, adapter and dongle](docs/images/hardware/debugger.jpg) |

A CC Debugger is required for the first flash. Verify the pinout and power wiring using the [step-by-step installation guide](docs/installation.en.md). Once programmed, the dongle operates independently over USB.

## Application screenshots

### BLE Scanner

Passively receive BLE advertisements, filter devices and inspect RSSI and advertising data.

![BLE Scanner](docs/images/gui/scanner.png)

### Packet History

Inspect decoded fields and raw packet bytes, and export PCAP or CSV.

![Packet History](docs/images/gui/packet.png)

### Diagnostics

Inspect receiver, channel, DMA, USB and queue counters.

![Diagnostics](docs/images/gui/diagnostics.png)

BLE screenshots use synthetic data for privacy; spectrum plots replay recorded measurements. See the [illustrated user guide](docs/user-guide.en.md) for more examples.

## Documentation

- [Equipment, wiring, backup, programming and troubleshooting](docs/installation.en.md)
- [Illustrated user guide](docs/user-guide.en.md)
- [Developer guide and GitHub Actions](docs/building.en.md)
- [USB protocol](docs/protocol.md) · [Test results](docs/validation.md) · [Changes](CHANGELOG.md)
- [Licenses and publication blockers](docs/licenses.md)

## Limits

RSSI shows relative received power. It cannot identify a transmitter or measure distance reliably. Channel overlays are guides. The scanner does not follow connections or receive Bluetooth Classic audio. A device can stop advertising or change address. Type, company and address hints do not prove identity. Only collect data you are authorized to use. Review captures before sharing.

