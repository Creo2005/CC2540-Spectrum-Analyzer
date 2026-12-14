use cc2540_spectrum::{device::Device,ble::{BlePacket,BleDecodedPacket},ble_devices::{BleDeviceDatabase,BleDeviceFilter,BleDeviceSort}};
use std::time::{Duration,Instant};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let port=std::env::args().nth(1).unwrap_or_else(||"COM3".into());
    println!("========== LIVE BLE DEVICE DATABASE TEST ==========");
    println!("PORT: {port}");
    let mut dev=Device::open(&port)?;
    if !dev.supports_ble()? { return Err("BLE capability missing".into()); }
    let mut db=BleDeviceDatabase::new();
    let mut total=0u64;
    let mut invalid_frames=0u64;
    let mut decode_errors=0u64;
    let mut crc_bad=0u64;
    let mut sequence_gaps=0u64;
    let mut previous_id:Option<u32>=None;
    let mut channels=[0u64;3];
    let mut queue_dropped=0u32;
    dev.ble_start()?;
    let start=Instant::now();
    let mut next_report=Duration::from_secs(10);
    let run=(||->Result<(),Box<dyn std::error::Error>> {
        while start.elapsed()<Duration::from_secs(60) {
            match dev.receive_ble(Duration::from_millis(200)) {
                Ok(frame)=>{
                    if frame.kind!=0x91 { continue; }
                    total+=1;
                    match BlePacket::decode(&frame) {
                        Ok(p)=>{
                            if let Some(prev)=previous_id { if p.frame_id!=prev.wrapping_add(1) { sequence_gaps+=1; } }
                            previous_id=Some(p.frame_id);
                            queue_dropped=queue_dropped.max(p.queue_dropped);
                            channels[(p.channel-37) as usize]+=1;
                            match BleDecodedPacket::decode(&p) {
                                Ok(decoded)=>{
                                    if !decoded.crc_valid { crc_bad+=1; }
                                    db.ingest(&decoded,Instant::now());
                                }
                                Err(_)=>decode_errors+=1,
                            }
                        }
                        Err(_)=>invalid_frames+=1,
                    }
                }
                Err(e) if e.to_string()=="Receive timeout"=>{},
                Err(e)=>return Err(e.into()),
            }
            db.maintenance(Instant::now());
            if start.elapsed()>=next_report {
                println!("PROGRESS: {:.1}s PACKETS={} ADDRESSES={} ACTIVE={}",start.elapsed().as_secs_f64(),total,db.len(),db.active_count(Instant::now()));
                next_report+=Duration::from_secs(10);
            }
        }
        Ok(())
    })();
    let stop=dev.ble_stop();
    run?;
    stop?;
    let now=Instant::now();
    let elapsed=start.elapsed().as_secs_f64();
    let (usb_crc,usb_header)=dev.transport_errors();
    let all=BleDeviceFilter::default();
    let rows=db.query(&all,BleDeviceSort::RssiCurrent,true,now);
    let named=db.query(&BleDeviceFilter { named_only:true,..Default::default() },BleDeviceSort::Name,false,now);
    let packet_sum:u64=rows.iter().map(|d|d.packet_count as u64).sum();
    let named_count=named.len();
    println!("========== SUMMARY ==========");
    println!("DURATION: {:.3} s",elapsed);
    println!("TOTAL PACKETS: {total}");
    println!("PACKETS/S: {:.2}",total as f64/elapsed);
    println!("CHANNELS 37/38/39: {:?}",channels);
    println!("INVALID FRAMES: {invalid_frames}");
    println!("DECODE ERRORS: {decode_errors}");
    println!("CRC24 BAD: {crc_bad}");
    println!("SEQUENCE GAPS: {sequence_gaps}");
    println!("USB CRC ERRORS: {usb_crc}");
    println!("USB HEADER ERRORS: {usb_header}");
    println!("HOST QUEUE DROPS: {}",dev.ble_pending_dropped());
    println!("HOST PENDING: {}",dev.ble_pending_count());
    println!("DEVICE QUEUE DROPS: {queue_dropped}");
    println!("========== DATABASE ==========");
    println!("ADDRESSES: {}",db.len());
    println!("ACTIVE: {}",db.active_count(now));
    println!("INACTIVE: {}",db.inactive_count(now));
    println!("NAMED: {named_count}");
    println!("ACCEPTED PACKETS: {}",db.accepted_packets);
    println!("REJECTED ADDRESS: {}",db.rejected_address);
    println!("PACKET SUM: {packet_sum}");
    println!("EXPIRED: {}",db.expired_devices);
    println!("EVICTED: {}",db.evicted_devices);
    println!("CAPACITY: {}",db.limits().max_devices);
    println!("========== DEVICES SORTED BY RSSI ==========");
    for d in &rows {
        println!("{} {:?} NAME={:?} RSSI={} AVG={:.2} EMA={:.2} PACKETS={} CH={:?}",d.address,d.address.address_type,d.display_name(),d.rssi_current,d.rssi_average(),d.rssi_ema,d.packet_count,d.channel_counts);
        println!("  MANUFACTURERS: {:?}",d.metadata.manufacturers);
        println!("  SERVICE UUIDS: {:?}",d.metadata.service_uuids);
        println!("  SERVICE DATA: {:?}",d.metadata.service_data);
    }
    println!("========== NAMED DEVICES ==========");
    for d in named { println!("{} {:?} PACKETS={}",d.address,d.display_name(),d.packet_count); }
    println!("========== TOP 10 BY PACKET COUNT ==========");
    for d in db.query(&all,BleDeviceSort::PacketCount,true,now).iter().take(10) {
        println!("{} {:?} PACKETS={}",d.address,d.display_name(),d.packet_count);
    }
    let sorted=rows.windows(2).all(|w|w[0].rssi_current>=w[1].rssi_current);
    println!("RSSI SORT VERIFIED: {sorted}");
    println!("========== FINAL DEVICE STATUS ==========");
    println!("{:?}",dev.ble_get_status()?);
    println!("{:?}",dev.ble_get_isr_status()?);
    println!("{:?}",dev.ble_get_channel_status()?);
    let pass=total>0 && !db.is_empty() && invalid_frames==0 && decode_errors==0 && crc_bad==0 && sequence_gaps==0 && usb_crc==0 && usb_header==0 && dev.ble_pending_dropped()==0 && queue_dropped==0 && channels.iter().all(|&v|v>0) && packet_sum==db.accepted_packets && db.accepted_packets+db.rejected_address==total && db.len()<=db.limits().max_devices && sorted;
    if !pass { return Err("Live database validation failed".into()); }
    println!("========== LIVE BLE DEVICE DATABASE PASS ==========");
    Ok(())
}
