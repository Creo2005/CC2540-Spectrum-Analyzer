use crate::ble::{BlePacket,BleDecodedPacket,BleStatus,BleIsrStatus,BleChannelStatus};
use crate::ble_devices::BleDeviceDatabase;
use crate::device::Device;
use crate::protocol::ble;
use std::sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}};
use std::time::{Duration,Instant,SystemTime};

pub const BLE_PACKET_BUFFER_CAPACITY:usize=20000;

#[derive(Debug,Clone)]
pub struct BlePacketRecord {
    pub received_at: SystemTime,
    pub monotonic_time: Instant,
    pub decoded: BleDecodedPacket,
}

#[derive(Debug,Default)]
pub struct BleWorkerState {
    pub database: BleDeviceDatabase,
    pub packet_buffer: std::collections::VecDeque<BlePacketRecord>,
    pub packet_buffer_evicted: u64,
    pub message: String,
    pub running: bool,
    pub packets: u64,
    pub packets_per_second: f64,
    pub invalid_frames: u64,
    pub decode_errors: u64,
    pub crc_bad: u64,
    pub sequence_gaps: u64,
    pub channels: [u64;3],
    pub usb_crc_errors: u64,
    pub usb_header_errors: u64,
    pub host_queue_dropped: u64,
    pub device_queue_dropped: u32,
    pub status: Option<BleStatus>,
    pub isr_status: Option<BleIsrStatus>,
    pub channel_status: Option<BleChannelStatus>,
}

pub type SharedBleState = Arc<Mutex<BleWorkerState>>;

fn poll_status(dev:&mut Device,shared:&SharedBleState)->Result<(),Box<dyn std::error::Error>> {
    let status=BleStatus::decode(&dev.ble_get_status()?)?;
    let isr=BleIsrStatus::decode(&dev.ble_get_isr_status()?)?;
    let channels=BleChannelStatus::decode(&dev.ble_get_channel_status()?)?;
    let mut s=shared.lock().unwrap();
    s.device_queue_dropped=status.queue_dropped;
    s.status=Some(status);
    s.isr_status=Some(isr);
    s.channel_status=Some(channels);
    (s.usb_crc_errors,s.usb_header_errors)=dev.transport_errors();
    s.host_queue_dropped=dev.ble_pending_dropped();
    Ok(())
}

pub fn run_ble_worker(port:String,shared:SharedBleState,stop:Arc<AtomicBool>) {
    *shared.lock().unwrap()=BleWorkerState{message:"Connecting...".into(),..Default::default()};
    let result=run(&port,&shared,&stop);
    let mut s=shared.lock().unwrap();
    s.running=false;
    s.message=match result { Ok(())=>"Stopped".into(),Err(e)=>format!("Error: {}",e) };
}

fn run(port:&str,shared:&SharedBleState,stop:&AtomicBool)->Result<(),Box<dyn std::error::Error>> {
    let mut dev=Device::open(port)?;
    let info=dev.get_info()?;
    if info.payload[4..6]!=[0x40,0x25] {return Err("Unsupported device".into());}
    if !dev.supports_ble()? {return Err("Firmware does not support BLE scanning".into());}
    if stop.load(Ordering::Relaxed) {return Ok(());}
    dev.ble_start()?;
    {let mut s=shared.lock().unwrap();s.running=true;s.message=format!("BLE scanning - {}",port);}
    let mut previous=None; let result=capture(&mut dev,shared,stop,&mut previous,false);
    let stopped=dev.ble_stop();
    let final_status=poll_status(&mut dev,shared); let drained=if stopped.is_ok(){capture(&mut dev,shared,stop,&mut previous,true)}else{Ok(())};
    result?;
    stopped?;
    final_status?; drained?;
    Ok(())
}

fn capture(dev:&mut Device,shared:&SharedBleState,stop:&AtomicBool,previous:&mut Option<u32>,drain:bool)->Result<(),Box<dyn std::error::Error>> {
    let drain_start=Instant::now();
    let mut rate_timer=Instant::now();
    let mut poll_timer=Instant::now();
    let mut rate_count=0u64;
    while if drain {drain_start.elapsed()<Duration::from_secs(2)} else {!stop.load(Ordering::Relaxed)} {
        match dev.receive_ble(Duration::from_millis(100)) {
            Ok(frame) if frame.kind==ble::PACKET => {
                match BlePacket::decode(&frame) {
                    Ok(packet)=>{
                        let mut s=shared.lock().unwrap();
                        s.packets+=1;
                        rate_count+=1;
                        s.channels[(packet.channel-37) as usize]+=1;
                        if previous.is_some_and(|v|packet.frame_id!=v.wrapping_add(1)){s.sequence_gaps+=1;}
                        *previous=Some(packet.frame_id);
                        s.device_queue_dropped=packet.queue_dropped;
                        match BleDecodedPacket::decode(&packet) {
                            Ok(decoded)=>{
                                if !decoded.crc_valid{s.crc_bad+=1;}
                                if !decoded.errors.is_empty(){s.decode_errors+=1;}
                                let now=Instant::now();
                                s.database.ingest(&decoded,now);
                                s.push_packet(BlePacketRecord{received_at:SystemTime::now(),monotonic_time:now,decoded});
                            }
                            Err(_)=>s.decode_errors+=1,
                        }
                    }
                    Err(_)=>shared.lock().unwrap().invalid_frames+=1,
                }
            }
            Ok(_)=>{},
            Err(e) if e.to_string()=="Receive timeout"=>{if drain {break;}},
            Err(e)=>return Err(e),
        }
        let now=Instant::now();
        {
            let mut s=shared.lock().unwrap();
            s.database.maintenance(now);
            (s.usb_crc_errors,s.usb_header_errors)=dev.transport_errors();
            s.host_queue_dropped=dev.ble_pending_dropped();
            let elapsed=rate_timer.elapsed().as_secs_f64();
            if elapsed>=1.0 {s.packets_per_second=rate_count as f64/elapsed;rate_count=0;rate_timer=now;}
        }
        if !drain && poll_timer.elapsed()>=Duration::from_secs(2) {poll_status(dev,shared)?;poll_timer=Instant::now();}
    }
    Ok(())
}


impl BleWorkerState {
    pub fn push_packet(&mut self,record:BlePacketRecord) {
        if self.packet_buffer.len()>=BLE_PACKET_BUFFER_CAPACITY {
            self.packet_buffer.pop_front();
            self.packet_buffer_evicted+=1;
        }
        self.packet_buffer.push_back(record);
    }
}

#[cfg(test)]
mod packet_buffer_tests {
    use super::*;
    fn record(id:u32)->BlePacketRecord {
        let mut data=vec![0x00,0x06,1,2,3,4,5,6];
        let crc=crate::ble::crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let packet=BlePacket{frame_id:id,queue_dropped:0,channel:37,flags:1,rssi_dbm:-60,receiver_metadata:34,data};
        BlePacketRecord{received_at:SystemTime::UNIX_EPOCH+Duration::from_millis(id as u64),monotonic_time:Instant::now(),decoded:BleDecodedPacket::decode(&packet).unwrap()}
    }
    #[test] fn empty_buffer(){let s=BleWorkerState::default();assert!(s.packet_buffer.is_empty());assert_eq!(s.packet_buffer_evicted,0);}
    #[test] fn insert_packet(){let mut s=BleWorkerState::default();s.push_packet(record(1));assert_eq!(s.packet_buffer.len(),1);assert_eq!(s.packet_buffer[0].decoded.packet.frame_id,1);}
    #[test] fn raw_pdu_preserved(){let mut s=BleWorkerState::default();let r=record(1);let raw=r.decoded.packet.data.clone();s.push_packet(r);assert_eq!(s.packet_buffer[0].decoded.packet.data,raw);assert!(s.packet_buffer[0].decoded.crc_valid);}
    #[test] fn timestamps_preserved(){let mut s=BleWorkerState::default();let r=record(123);let wall=r.received_at;let mono=r.monotonic_time;s.push_packet(r);assert_eq!(s.packet_buffer[0].received_at,wall);assert_eq!(s.packet_buffer[0].monotonic_time,mono);}
    #[test] fn chronological_order(){let mut s=BleWorkerState::default();for i in 0..100{s.push_packet(record(i));}for (i,r) in s.packet_buffer.iter().enumerate(){assert_eq!(r.decoded.packet.frame_id,i as u32);}}
    #[test] fn exact_capacity(){let mut s=BleWorkerState::default();for i in 0..BLE_PACKET_BUFFER_CAPACITY{s.push_packet(record(i as u32));}assert_eq!(s.packet_buffer.len(),BLE_PACKET_BUFFER_CAPACITY);assert_eq!(s.packet_buffer_evicted,0);}
    #[test] fn overflow_evicts_oldest(){let mut s=BleWorkerState::default();for i in 0..=BLE_PACKET_BUFFER_CAPACITY{s.push_packet(record(i as u32));}assert_eq!(s.packet_buffer.len(),BLE_PACKET_BUFFER_CAPACITY);assert_eq!(s.packet_buffer.front().unwrap().decoded.packet.frame_id,1);assert_eq!(s.packet_buffer.back().unwrap().decoded.packet.frame_id,BLE_PACKET_BUFFER_CAPACITY as u32);assert_eq!(s.packet_buffer_evicted,1);}
    #[test] fn stress_50000(){let mut s=BleWorkerState::default();for i in 0..50000{s.push_packet(record(i));}assert_eq!(s.packet_buffer.len(),20000);assert_eq!(s.packet_buffer_evicted,30000);assert_eq!(s.packet_buffer.front().unwrap().decoded.packet.frame_id,30000);assert_eq!(s.packet_buffer.back().unwrap().decoded.packet.frame_id,49999);}
    #[test] fn decoded_fields_preserved(){let mut s=BleWorkerState::default();let r=record(42);let decoded=r.decoded.clone();s.push_packet(r);assert_eq!(s.packet_buffer[0].decoded,decoded);}
}
