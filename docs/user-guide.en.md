# Using the Windows application

[English](user-guide.en.md) · [Українська](user-guide.uk.md) · [Installation](installation.en.md)

These are captures of the application renderer in a local documentation build. Spectrum plots replay 135 sweeps from our CC2540. The BLE screens use synthetic advertisements, names and counters to protect bystanders. They illustrate controls, not RF performance.

## Main window

Use REFRESH to update the port list. START opens the selected port. STOP releases it. Empty plots before the first sweep are normal.

![Main window](images/gui/main.png)

## Spectrum Analyzer

Frequency runs left to right. Less negative dBm means a stronger signal. Toggle MIN, AVG and MAX to compare ten samples per frequency. FIT VIEW restores the plot bounds.

![Spectrum Analyzer](images/gui/spectrum.png)

## Waterfall

New rows appear at the top. Pick a source and duration. The color limits control contrast. Hover over the plot to inspect frequency and time.

![Waterfall](images/gui/waterfall.png)

## MAX HOLD

Compare the gold maximum since reset with the current green MAX. RESET HOLD clears stored peaks during a scan. Hiding a trace only changes the view.

![MAX HOLD](images/gui/hold.png)

## Channel overlays

Wi-Fi, Zigbee and BLE checkboxes mark frequency ranges. They do not decode the source of a peak. RESET LAYOUT restores UI defaults.

![Channel overlays](images/gui/overlay.png)

## BLE Scanner

Search by name, address fragment, company, type or UUID. Narrow by signal, channel and address type. Sort by Company / hint or Device Type. Select a MAC address to open the inspector.

![BLE Scanner](images/gui/scanner.png)

## Advertising Data

The inspector combines fields received from the selected address. Scroll down to see local name, appearance, company data and services when supplied. Freeze holds this view until Resume.

![Advertising Data](images/gui/details.png)

## RSSI History

The line follows up to 256 recent samples. Colored points distinguish channels 37, 38 and 39. The time axis is relative to now.

![RSSI History](images/gui/rssi.png)

## Find Device

Select a live device and press Find Device. The bar averages up to 15 samples from the last three seconds. Move slowly. Reset baseline sets a new reference. No recent samples means the signal is stale.

![Find Device](images/gui/find.png)

## Known Devices

Enter a custom name and press Save. Known only filters the table. Forget removes the local label. Windows Bluetooth → Refresh queries Windows separately. A Windows entry alone does not indicate a received packet.

![Known Devices](images/gui/known.png)

## Raw HEX

Raw HEX shows the most recent PDU, channel and CRC24 comparison. Offsets count bytes from the PDU header.

![Raw HEX](images/gui/raw.png)

## Statistics

Compare packet counts by channel and PDU type, time since first and last observation, and the latest frame ID.

![Statistics](images/gui/statistics.png)

## Packet History

Select a row for its bytes and decoded fields. Pause freezes the displayed records while reception continues. The host retains up to 20,000 records. Auto Scroll follows new entries.

![Packet History](images/gui/packet.png)

## Export

Choose All or Filtered before Export PCAP or Export Packets CSV. BLE Scanner has Export Devices CSV. In Spectrum Analyzer use EXPORT SPECTRUM, EXPORT HISTORY or SAVE PNG with the selected plot. Choose the destination in the file dialog.

![Export](images/gui/export.png)

## Diagnostics

Session RX counts packets at the PC. Firmware counters can span sessions. Check RF errors, DMA timeouts, queue drops and USB CRC independently. Guarded FIFO reads do not increment DMA completions.

![Diagnostics](images/gui/diagnostics.png)

