use cc2540_spectrum::{device::Device, ble::{BlePacket, BleStatus, BleIsrStatus, BleChannelStatus}};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "COM3".into());
    println!("Opening {}", port);
    let mut d = Device::open(&port)?;
    let info = d.get_info()?;
    println!("Firmware: {}.{}.{}", info.payload[1], info.payload[2], info.payload[3]);
    if u16::from_le_bytes([info.payload[4],info.payload[5]]) != 0x2540 { return Err("Unexpected chip".into()); }
    if !d.supports_ble()? { return Err("BLE capability missing".into()); }
    println!("BLE CAPABILITY: PASS");
    let initial = BleStatus::decode(&d.ble_get_status()?)?;
    let initial_isr = BleIsrStatus::decode(&d.ble_get_isr_status()?)?;
    let initial_ch = BleChannelStatus::decode(&d.ble_get_channel_status()?)?;
    println!("INITIAL STATUS: {:?}", initial);
    println!("INITIAL ISR: {:?}", initial_isr);
    println!("INITIAL CHANNELS: {:?}", initial_ch);
    d.ble_start()?;
    println!("START ACK: PASS");
    let start = Instant::now();
    let mut next_status = Duration::from_secs(2);
    let mut counts = [0u64;3];
    let mut rssi_min = [i16::MAX;3];
    let mut rssi_max = [i16::MIN;3];
    let mut rssi_sum = [0i64;3];
    let mut previous: Option<u32> = None;
    let mut discontinuities = 0u64;
    let mut invalid = 0u64;
    let mut crc24_ok = [0u64;3];
    let mut crc24_bad = [0u64;3];
    let mut rssi_mismatch = 0u64;
    let mut timeouts = 0u64;
    let mut deferred_max = 0usize;
    let mut queue_dropped = 0u32;
    let mut diagnostics = 0u32;
    let run = (|| -> Result<(), Box<dyn std::error::Error>> {
        while start.elapsed() < Duration::from_secs(30) {
            if start.elapsed() >= next_status {
                let s = BleStatus::decode(&d.ble_get_status()?)?;
                let i = BleIsrStatus::decode(&d.ble_get_isr_status()?)?;
                let c = BleChannelStatus::decode(&d.ble_get_channel_status()?)?;
                diagnostics += 1;
                deferred_max = deferred_max.max(d.ble_pending_count());
                println!("DIAG {}: OK={} CRC_BAD={} DMA={} RF_ERR={} CH={:?} DEFERRED={}", diagnostics,s.packets_ok,s.packets_crc_bad,i.dma_completed,i.rf_errors,c.packets_ok,d.ble_pending_count());
                next_status += Duration::from_secs(2);
            }
            let f = match d.receive_ble(Duration::from_millis(200)) {
                Ok(f) => f,
                Err(e) if e.to_string() == "Receive timeout" => { timeouts += 1; continue; }
                Err(e) => return Err(e),
            };
            match BlePacket::decode(&f) {
                Ok(p) => {
                    let ch = (p.channel-37) as usize;
                    if let Some(last) = previous {
                        if p.frame_id != last.wrapping_add(1) { discontinuities += 1; }
                    }
                    previous = Some(p.frame_id);
                    counts[ch] += 1;
                    if p.crc24_valid() {
                        crc24_ok[ch] += 1;
                    } else {
                        crc24_bad[ch] += 1;
                        println!("CRC24 MISMATCH: frame={} channel={} received={:06X} calculated={:06X}",p.frame_id,p.channel,p.crc24_received(),p.crc24_calculated());
                    }
                    if p.rssi_dbm != p.receiver_metadata as i16 - 94 { rssi_mismatch += 1; }
                    rssi_min[ch] = rssi_min[ch].min(p.rssi_dbm);
                    rssi_max[ch] = rssi_max[ch].max(p.rssi_dbm);
                    rssi_sum[ch] += p.rssi_dbm as i64;
                    queue_dropped = p.queue_dropped;
                }
                Err(e) => { invalid += 1; println!("INVALID FRAME: {}",e); }
            }
        }
        Ok(())
    })();
    let elapsed = start.elapsed().as_secs_f64();
    let stop = d.ble_stop();
    run?;
    stop?;
    println!("STOP ACK: PASS");
    let final_status = BleStatus::decode(&d.ble_get_status()?)?;
    let final_isr = BleIsrStatus::decode(&d.ble_get_isr_status()?)?;
    let final_ch = BleChannelStatus::decode(&d.ble_get_channel_status()?)?;
    let (crc_errors,header_errors) = d.transport_errors();
    let total: u64 = counts.iter().sum();
    println!("\n========== LIVE TEST RESULTS ==========");
    println!("ELAPSED: {:.3} s",elapsed);
    println!("TOTAL PACKETS: {}",total);
    println!("PACKETS/SEC: {:.2}",total as f64/elapsed);
    for ch in 0..3 {
        if counts[ch] > 0 {
            println!("CH{}: {} packets, RSSI min={} max={} avg={:.2}",37+ch,counts[ch],rssi_min[ch],rssi_max[ch],rssi_sum[ch] as f64/counts[ch] as f64);
        } else { println!("CH{}: NO PACKETS",37+ch); }
    }
    println!("LAST FRAME: {:?}",previous);
    println!("HOST CRC24 OK: {}",crc24_ok.iter().sum::<u64>());
    println!("HOST CRC24 BAD: {}",crc24_bad.iter().sum::<u64>());
    println!("CRC24 OK BY CHANNEL: {:?}",crc24_ok);
    println!("CRC24 BAD BY CHANNEL: {:?}",crc24_bad);
    println!("RSSI METADATA MISMATCH: {}",rssi_mismatch);
    if crc24_bad.iter().sum::<u64>() != 0 || rssi_mismatch != 0 || crc24_ok.iter().sum::<u64>() != total { return Err("HOST CRC24 OR RSSI VALIDATION FAILED".into()); }
    println!("SEQUENCE DISCONTINUITIES: {}",discontinuities);
    println!("INVALID PACKETS: {}",invalid);
    println!("USB CRC ERRORS: {}",crc_errors);
    println!("USB HEADER ERRORS: {}",header_errors);
    println!("RECEIVE TIMEOUTS: {}",timeouts);
    println!("DIAGNOSTIC POLLS: {}",diagnostics);
    println!("HOST DEFERRED MAX: {}",deferred_max);
    println!("HOST QUEUE DROPPED: {}",d.ble_pending_dropped());
    println!("DEVICE QUEUE DROPPED LAST FRAME: {}",queue_dropped);
    println!("DEVICE QUEUE DROPPED DELTA: {}",final_status.queue_dropped.wrapping_sub(initial.queue_dropped));
    println!("FINAL STATUS: {:?}",final_status);
    println!("FINAL ISR: {:?}",final_isr);
    println!("FINAL CHANNELS: {:?}",final_ch);
    if counts.contains(&0) || diagnostics == 0 || discontinuities != 0 || invalid != 0 || crc_errors != 0 || header_errors != 0 || d.ble_pending_dropped() != 0 || final_status.queue_dropped.wrapping_sub(initial.queue_dropped) != 0 {
        return Err("LIVE BLE TEST FAILED".into());
    }
    println!("RUST LIVE BLE USB TEST: PASS");
    Ok(())
}
