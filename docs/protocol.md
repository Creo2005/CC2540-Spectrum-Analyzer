# USB CDC protocol v1

Open the serial port with DTR asserted. Releasing DTR ends the session. Multi-byte numbers use little-endian order. One frame can span multiple USB reads.

| Byte offset | Field |
| --- | --- |
| 0–1 | AA 55 |
| 2 | Version 01 |
| 3 | Message type |
| 4–5 | Sequence number |
| 6–7 | Payload size N, up to 512 |
| 8…7+N | Payload |
| 8+N…9+N | CRC16 over bytes 2…7+N, polynomial 0x1021, initial 0xFFFF, no reflection or final XOR |

All commands below have zero payload bytes. Replies echo the request sequence. An ACK (F0) contains the command and zero. An error (F1) contains the command and a code: 1 unknown, 2 length, 3 busy, 4 RF failure. Starting a different mode requires stopping the active mode first.

| Request | Reply | Payload bytes |
| --- | --- | ---: |
| 01 Info | 81 | 16 |
| 02 Spectrum status | 82 | 20 |
| 03 Start spectrum, 04 Stop spectrum, 06 Reset hold | F0 | 2 |
| 10 Start BLE, 11 Stop BLE | F0 | 2 |
| 12 BLE status | 92 | 44 |
| 13 ISR status | 93 | 32 |
| 14 Channel status | 94 | 60 |
| 15 Receiver detail | 95 | 41 |

**90 Spectrum** contains three u32 values (count, sweep time in microseconds, dropped frames), a u16 start frequency, u8 step, u8 point count, then five 40-byte arrays (minimum, mean, maximum, hold and error). RSSI is signed with 0x80 reserved for missing data.

**91 BLE** contains u32 frame ID, u32 queue drops, u8 channel, u8 flags, i16 RSSI in dBm, u8 receiver metadata, u8 length, then 5–68 bytes of PDU including CRC24. The low 16 bits of each stream counter provide the frame sequence. Stream frames may occur while waiting for a command reply.

**95 Receiver detail** contains ten u32 counters in order: DMA busy, ring full, missing first byte, missing second byte, RF IRQ, aborted DMA, discarded on stop, recovery, guarded reads and short frames. The last byte is the accumulated RF error mask. See [USB implementation](../firmware/combined_usb.c) and [Rust parser](../host/src/protocol.rs).
