# From a new dongle to your first signal

[English](installation.en.md) · [Українська](installation.uk.md) · [Using the app](user-guide.en.md)

## 1. Check the hardware

Use a **CC2540F256 USB dongle** with a 32 MHz crystal, antenna, native USB data connection and accessible DEBUG signals. The tested board is marked CC2540F256 on the chip and has a 2×5 header next to the USB plug. A generic Bluetooth adapter, a CC2541 or a serial-only HM-10 module cannot substitute for this board. Match the chip marking and the board schematic before connecting cables.

![Front of the tested board. USB at left, antenna at right, DEBUG below the upper button.](images/hardware/dongle.jpg)

![Magnified chip marking CC2540 F256](images/hardware/chip.jpg)

For the first flash, prepare a TI CC Debugger, its USB data cable, a matching 10-wire ribbon and the appropriate pitch adapter. You need two USB connections for the power method below. Once programmed, the dongle operates on its own.

## 2. Download and extract

Open [GitHub Releases → v4.0.2](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/tag/v4.0.2) → **Assets**.

| File | When to use it |
| --- | --- |
| [CC2540-Complete-v4.0.2-Windows-x64.zip](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/download/v4.0.2/CC2540-Complete-v4.0.2-Windows-x64.zip) | First installation. Right-click → Extract All. Includes the EXE, HEX and both guides. |
| [CC2540-Firmware-v4.0.2.hex](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/download/v4.0.2/CC2540-Firmware-v4.0.2.hex) | Firmware only. Select this file in the programmer. |
| [CC2540-GUI-v4.0.2-Windows-x64.zip](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/download/v4.0.2/CC2540-GUI-v4.0.2-Windows-x64.zip) | Desktop app only for an already programmed dongle. |

Source code archives are for developers. To check a download, use Windows PowerShell’s Get-FileHash on the downloaded file and compare its SHA256 with SHA256SUMS.txt. If it differs, stop and download again. Already running 4.0.2? Go to step 7.

## 3. Install the programmer and drivers

1. Download the original 8051 version of [TI SmartRF Flash Programmer](https://www.ti.com/tool/FLASH-PROGRAMMER) **1.x** (tested with 1.13.10. Avoid Flash Programmer 2 for this chip).
2. Extract the TI archive, run the installer and install its TI USB drivers. If prompted by Windows, verify the Texas Instruments publisher. Connect the CC Debugger by USB. Check Device Manager for CC Debugger without a warning triangle. If missing, reinstall the TI drivers via the [CC Debugger](https://www.ti.com/tool/CC-DEBUGGER).
3. Unplug both units before attaching the ribbon. The debugger driver is separate from the USB serial driver used after programming.

## 4. Connect the target safely

![CC Debugger, adapter and dongle connected by ribbon cables before applying target power](images/hardware/debugger.jpg)

The photograph shows the cable assembly. It cannot verify the pinout of a different board. Use the pin 1 marks at both ends, the board schematic and TI figures 2–5. Do not rely on ribbon color alone. The numbers below refer to the TI debugger target connector.

| TI pin | Signal | CC2540 |
| ---: | --- | --- |
| 1 | GND | Common ground |
| 2 | VDD sense | Target logic supply reference, typically 3.3 V |
| 3 | DC | P2.2 · Debug clock |
| 4 | DD | P2.1 · Bidirectional debug data |
| 7 | RESETn | Active-low reset |
| 9 | 3.3 V OUT | **Leave disconnected for USB-powered targets** |

Use one source for the target. For this procedure, power the dongle through its own USB connector. Make sure debugger pin 9 is isolated from the board supply before using the ribbon. Pin 2 must still sense target VDD. Never feed USB 5 V into VDD, DD, DC or RESET. If you cannot verify pin 1 or the supply wiring, stop. Connect the debugger USB cable and the dongle USB plug only after checking the wiring.

Press RESET on the CC Debugger. Green indicates a detected target. Red means detection failed. Open SmartRF Flash Programmer, select **System-on-Chip**, and confirm that the chip column shows **CC2540**. If several programmers are connected, disconnect the others.

[TI CC Debugger guide, §6–7](https://www.ti.com/lit/ug/swru197h/swru197h.pdf) · [SmartRF Flash Programmer manual](https://www.ti.com/lit/ug/swru069g/swru069g.pdf)

## 5. Save the original firmware first

1. Select the CC2540 row. In **Flash image** choose a new writable file such as `CC2540-factory-backup.hex`. Keep this separate from the downloaded HEX.
2. Select **Read flash into hex-file**, then **Perform actions**. Wait for successful completion. Check that the file exists and has nonzero size. Read again to another file and compare the two hashes.
3. **If reading is locked, fails or produces different data, do not erase.** Keep a second copy offline. The backup can contain device-specific identifiers. Never upload it to GitHub.

## 6. Program and verify

1. Change **Flash image** to `CC2540-Firmware-v4.0.2.hex`. Recheck the target and filename. Leave lock and address-writing options disabled.
2. Select **Erase, program and verify**. This erases the current firmware. Click **Perform actions** once and leave both cables attached until verification succeeds. If verification fails, keep the backup and check wiring and power before retrying.
3. Close the programmer, unplug both USB connections, remove the ribbon, then plug only the dongle into the PC. To restore, repeat step 6 using the verified backup from this same unit.

## 7. Find the COM port and start

Open Device Manager → Ports (COM & LPT). Look for USB Serial Device (COMx) using Windows’ built-in USB CDC driver. Unplug and reinsert the dongle to confirm which entry changes. Hardware IDs should include VID_1FFB and PID_2200 for this build. Run the extracted cc2540-gui.exe, click REFRESH, select that port, choose Spectrum Analyzer and press START. The frame count should increase. Stop, switch to BLE Scanner and start again.

| Symptom | Check |
| --- | --- |
| Red LED | Power down. Check pin 1, VDD sense, ground, DD/DC and RESETn. Reconnect and press debugger RESET. |
| Green LED, no target in software | Check the debugger USB data cable, TI driver and System-on-Chip mode. Close other TI programs. |
| No COM port | Remove the programmer, power-cycle the dongle and try a direct USB port. Check Windows Update and the verified HEX. |
| Access denied / busy | Close serial terminals and duplicate GUI windows. Stop the active scan before changing modes. |
| No BLE rows | Reset filters and test a known advertiser. A paired accessory may be silent. |
| Window fails to open | Check 64-bit Windows, unpack all files and update the graphics driver for OpenGL. |
