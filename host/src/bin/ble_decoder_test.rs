use cc2540_spectrum::{device::Device,ble::{BlePacket,BleDecodedPacket}};
use std::{collections::{BTreeMap,HashSet},time::{Duration,Instant}};

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "COM3".to_string());
    let mut dev = Device::open(&port)?;
    if !dev.supports_ble()? { return Err("BLE capability missing".into()); }
    println!("========== LIVE BLE PDU DECODER TEST ==========");
    println!("PORT: {}",port);
    let mut total = 0u64;
    let mut decoded = 0u64;
    let mut clean = 0u64;
    let mut crc_bad = 0u64;
    let mut frame_bad = 0u64;
    let mut decode_bad = 0u64;
    let mut seq_gaps = 0u64;
    let mut previous: Option<u32> = None;
    let mut channels = [0u64;3];
    let mut pdu_types = BTreeMap::new();
    let mut errors = BTreeMap::new();
    let mut devices = HashSet::new();
    let mut named = HashSet::new();
    let mut names = BTreeMap::new();
    let mut companies = BTreeMap::new();
    let mut uuids = BTreeMap::new();
    let mut service_uuids = BTreeMap::new();
    let mut ad_types = BTreeMap::new();
    let mut metadata = [0u64;8];
    let mut samples = HashSet::new();
    let mut non_packet = 0u64;
    dev.ble_start()?;
    let start = Instant::now();
    let run = (|| -> Result<(),Box<dyn std::error::Error>> {
        while start.elapsed() < Duration::from_secs(30) {
            let frame = match dev.receive_ble(Duration::from_millis(200)) {
                Ok(f) => f,
                Err(e) if e.to_string() == "Receive timeout" => continue,
                Err(e) => return Err(e.into()),
            };
            if frame.kind != 0x91 { non_packet += 1; continue; }
            total += 1;
            let p = match BlePacket::decode(&frame) {
                Ok(p) => p,
                Err(e) => { frame_bad += 1; *errors.entry(e.to_string()).or_insert(0u64) += 1; continue; }
            };
            if let Some(prev) = previous {
                if p.frame_id != prev.wrapping_add(1) { seq_gaps += 1; }
            }
            previous = Some(p.frame_id);
            channels[(p.channel-37) as usize] += 1;
            let d = match BleDecodedPacket::decode(&p) {
                Ok(d) => d,
                Err(e) => { decode_bad += 1; *errors.entry(e.to_string()).or_insert(0u64) += 1; continue; }
            };
            decoded += 1;
            if d.is_clean() { clean += 1; }
            for e in &d.errors { *errors.entry(e.clone()).or_insert(0u64) += 1; }
            if !d.crc_valid { crc_bad += 1; continue; }
            *pdu_types.entry(d.header.pdu_type.name()).or_insert(0u64) += 1;
            if let Some(addr) = d.transmitter() {
                devices.insert(addr);
                if let Some(n) = &d.local_name {
                    named.insert(addr);
                    names.insert(format!("{} {:?}",addr,addr.address_type),n.name.clone());
                }
                if samples.len() < 20 && samples.insert(addr) {
                    println!("SAMPLE: CH{} RSSI={} PDU={} ADDR={} TYPE={:?} NAME={:?}",p.channel,p.rssi_dbm,d.header.pdu_type.name(),addr,addr.address_type,d.local_name.as_ref().map(|n| &n.name));
                    println!("  RAW: {}",p.data.iter().map(|b| format!("{:02X}",b)).collect::<Vec<_>>().join(" "));
                    println!("  CRC24: {:06X} / {:06X}",d.crc_received,d.crc_calculated);
                    println!("  MANUFACTURERS: {:?}",d.manufacturers);
                    println!("  UUID LISTS: {:?}",d.uuid_lists);
                    println!("  SERVICE DATA: {:?}",d.service_data);
                    println!("  ERRORS: {:?}",d.errors);
                }
            }
            if let Some(ad) = &d.advertising {
                metadata[0] += 1;
                for a in &ad.structures { *ad_types.entry(a.ad_type).or_insert(0u64) += 1; }
            }
            if d.local_name.is_some() { metadata[1] += 1; }
            if !d.manufacturers.is_empty() { metadata[2] += 1; }
            if !d.uuid_lists.is_empty() { metadata[3] += 1; }
            if !d.service_data.is_empty() { metadata[4] += 1; }
            if d.flags.is_some() { metadata[5] += 1; }
            if d.tx_power_dbm.is_some() { metadata[6] += 1; }
            if d.appearance.is_some() || d.advertising_interval_units.is_some() { metadata[7] += 1; }
            for m in &d.manufacturers {
                *companies.entry(m.company_id).or_insert(0u64) += 1;
            }
            for list in &d.uuid_lists {
                for u in &list.uuids {
                    *uuids.entry(u.to_string()).or_insert(0u64) += 1;
                }
            }
            for s in &d.service_data {
                *service_uuids.entry(s.uuid.to_string()).or_insert(0u64) += 1;
            }
        }
        Ok(())
    })();
    let elapsed = start.elapsed().as_secs_f64();
    let stopped = dev.ble_stop();
    run?;
    stopped?;
    let (usb_crc,usb_header) = dev.transport_errors();
    println!("========== SUMMARY ==========");
    println!("DURATION: {:.3} s",elapsed);
    println!("TOTAL FRAMES: {}",total);
    println!("DECODED: {}",decoded);
    println!("CLEAN: {}",clean);
    println!("CRC24 BAD: {}",crc_bad);
    println!("FRAME BAD: {}",frame_bad);
    println!("DECODE FAILED: {}",decode_bad);
    println!("SEQUENCE GAPS: {}",seq_gaps);
    println!("NON PACKET FRAMES: {}",non_packet);
    println!("PACKETS/S: {:.2}",total as f64/elapsed);
    println!("CHANNELS 37/38/39: {:?}",channels);
    println!("UNIQUE TRANSMITTER ADDRESSES: {}",devices.len());
    println!("NAMED ADDRESSES: {}",named.len());
    println!("USB CRC ERRORS: {}",usb_crc);
    println!("USB HEADER ERRORS: {}",usb_header);
    println!("HOST QUEUE DROPS: {}",dev.ble_pending_dropped());
    println!("HOST PENDING: {}",dev.ble_pending_count());
    println!("========== PDU TYPES ==========");
    for (k,v) in &pdu_types { println!("{}: {}",k,v); }
    println!("========== METADATA COUNTS ==========");
    for (i,k) in ["Advertising","Local Name","Manufacturer","UUID Lists","Service Data","Flags","TX Power","Appearance/Interval"].iter().enumerate() { println!("{}: {}",k,metadata[i]); }
    println!("========== DEVICE NAMES ==========");
    for (k,v) in &names { println!("{}: {:?}",k,v); }
    println!("========== COMPANY IDS ==========");
    for (k,v) in &companies { println!("0x{:04X} {:?}: {}",k,cc2540_spectrum::ble::company_name(*k),v); }
    println!("========== SERVICE UUID LISTS ==========");
    for (k,v) in &uuids { println!("{}: {}",k,v); }
    println!("========== SERVICE DATA UUIDS ==========");
    for (k,v) in &service_uuids { println!("{}: {}",k,v); }
    println!("========== AD TYPES ==========");
    for (k,v) in &ad_types { println!("0x{:02X}: {}",k,v); }
    println!("========== DECODER ERRORS ==========");
    for (k,v) in &errors { println!("{}: {}",k,v); }
    println!("========== FINAL DEVICE STATUS ==========");
    println!("{:?}",dev.ble_get_status()?);
    println!("{:?}",dev.ble_get_isr_status()?);
    println!("{:?}",dev.ble_get_channel_status()?);
    if total == 0 || decoded != total || frame_bad != 0 || decode_bad != 0 || crc_bad != 0 || seq_gaps != 0 || usb_crc != 0 || usb_header != 0 || dev.ble_pending_dropped() != 0 || channels.contains(&0) || metadata[0] == 0 {
        return Err("Live decoder validation failed".into());
    }
    println!("========== LIVE BLE PDU DECODER PASS ==========");
    Ok(())
}