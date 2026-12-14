use cc2540_spectrum::ble_worker::{BleWorkerState,run_ble_worker};
use std::sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}};
use std::thread;
use std::time::{Duration,Instant};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let port=std::env::args().nth(1).unwrap_or_else(||"COM3".into());
    let shared=Arc::new(Mutex::new(BleWorkerState::default()));
    let stop=Arc::new(AtomicBool::new(false));
    let worker_state=shared.clone();
    let worker_stop=stop.clone();
    println!("========== LIVE BLE WORKER TEST ==========");
    println!("PORT: {}",port);
    let handle=thread::spawn(move||run_ble_worker(port,worker_state,worker_stop));
    let start=Instant::now();
    let mut next_report=Duration::from_secs(5);
    let mut observed_running=false;
    let mut status_updates=0u64;
    let mut previous_switches=None;
    while start.elapsed()<Duration::from_secs(60) && !handle.is_finished() {
        thread::sleep(Duration::from_millis(100));
        let s=shared.lock().unwrap();
        observed_running|=s.running;
        if let Some(status)=&s.status {
            if previous_switches!=Some(status.channel_switches) {status_updates+=1;previous_switches=Some(status.channel_switches);}
        }
        if start.elapsed()>=next_report {
            println!("TIME={:.1}s RUNNING={} PACKETS={} PPS={:.2} ADDRESSES={} ACTIVE={} CHANNELS={:?} MESSAGE={}",start.elapsed().as_secs_f64(),s.running,s.packets,s.packets_per_second,s.database.len(),s.database.active_count(Instant::now()),s.channels,s.message);
            next_report+=Duration::from_secs(5);
        }
    }
    let full_duration=start.elapsed()>=Duration::from_secs(60);
    println!("========== STOP REQUEST ==========");
    let stop_time=Instant::now();
    stop.store(true,Ordering::Relaxed);
    while !handle.is_finished() && stop_time.elapsed()<Duration::from_secs(15) {thread::sleep(Duration::from_millis(20));}
    if !handle.is_finished(){return Err("Worker stop timeout".into());}
    handle.join().map_err(|_|"Worker thread panicked")?;
    println!("STOP LATENCY: {:.3} s",stop_time.elapsed().as_secs_f64());
    let s=shared.lock().unwrap();
    println!("========== FINAL WORKER STATE ==========");
    println!("MESSAGE: {}",s.message);
    println!("RUNNING: {}",s.running);
    println!("OBSERVED RUNNING: {}",observed_running);
    println!("FULL DURATION: {}",full_duration);
    println!("PACKETS: {}",s.packets);
    println!("PACKETS/S: {:.2}",s.packets_per_second);
    println!("CHANNELS: {:?}",s.channels);
    println!("INVALID FRAMES: {}",s.invalid_frames);
    println!("DECODE ERRORS: {}",s.decode_errors);
    println!("CRC24 BAD: {}",s.crc_bad);
    println!("SEQUENCE GAPS: {}",s.sequence_gaps);
    println!("USB CRC ERRORS: {}",s.usb_crc_errors);
    println!("USB HEADER ERRORS: {}",s.usb_header_errors);
    println!("HOST QUEUE DROPS: {}",s.host_queue_dropped);
    println!("DEVICE QUEUE DROPS: {}",s.device_queue_dropped);
    println!("STATUS UPDATES: {}",status_updates);
    println!("DATABASE ADDRESSES: {}",s.database.len());
    println!("DATABASE ACCEPTED: {}",s.database.accepted_packets);
    println!("DATABASE REJECTED CRC: {}",s.database.rejected_crc);
    println!("DATABASE REJECTED ADDRESS: {}",s.database.rejected_address);
    println!("STATUS: {:?}",s.status);
    println!("ISR STATUS: {:?}",s.isr_status);
    println!("CHANNEL STATUS: {:?}",s.channel_status);
    let capacity=cc2540_spectrum::ble_worker::BLE_PACKET_BUFFER_CAPACITY;
    let buffer_len=s.packet_buffer.len();
    let sequence_ok=s.packet_buffer.iter().zip(s.packet_buffer.iter().skip(1)).all(|(a,b)|b.decoded.packet.frame_id==a.decoded.packet.frame_id.wrapping_add(1));
    let timestamps_ok=s.packet_buffer.iter().zip(s.packet_buffer.iter().skip(1)).all(|(a,b)|b.monotonic_time>=a.monotonic_time);
    let crc_ok=s.packet_buffer.iter().all(|r|r.decoded.crc_valid && r.decoded.packet.crc24_valid());
    let buffer_ok=buffer_len>0 && buffer_len<=capacity && buffer_len as u64+s.packet_buffer_evicted==s.packets && sequence_ok && timestamps_ok && crc_ok;
    println!("========== PACKET BUFFER VALIDATION ==========");
    println!("BUFFER CAPACITY: {}",capacity);
    println!("BUFFER LENGTH: {}",buffer_len);
    println!("BUFFER EVICTED: {}",s.packet_buffer_evicted);
    println!("BUFFER SEQUENCE OK: {}",sequence_ok);
    println!("BUFFER TIMESTAMPS OK: {}",timestamps_ok);
    println!("BUFFER CRC24 OK: {}",crc_ok);
    println!("FIRST FRAME ID: {:?}",s.packet_buffer.front().map(|r|r.decoded.packet.frame_id));
    println!("LAST FRAME ID: {:?}",s.packet_buffer.back().map(|r|r.decoded.packet.frame_id));
    println!("BUFFER VALIDATION: {}",buffer_ok);
    let pass=buffer_ok && full_duration && observed_running && !s.running && s.message=="Stopped" && s.packets>0 && s.channels.iter().all(|&v|v>0) && s.channels.iter().sum::<u64>()==s.packets && s.invalid_frames==0 && s.decode_errors==0 && s.crc_bad==0 && s.sequence_gaps==0 && s.usb_crc_errors==0 && s.usb_header_errors==0 && s.host_queue_dropped==0 && s.device_queue_dropped==0 && !s.database.is_empty() && s.database.accepted_packets+s.database.rejected_address+s.database.rejected_crc==s.packets && status_updates>=10 && s.status.as_ref().is_some_and(|v|!v.streaming && u64::from(v.frames_submitted)==s.packets && v.queue_count==0) && s.isr_status.is_some() && s.channel_status.is_some();
    if !pass{return Err("Live worker validation failed".into());}
    println!("========== LIVE BLE WORKER PASS ==========");
    Ok(())
}
