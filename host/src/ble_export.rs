use std::io::{self,Write};
use std::time::UNIX_EPOCH;
use crate::ble_worker::BlePacketRecord;

pub const PCAP_LINKTYPE:u32=256;
pub const PCAP_SNAPLEN:u32=65535;
pub const BLE_ADV_ACCESS_ADDRESS:u32=0x8E89BED6;

fn put16<W:Write>(w:&mut W,v:u16)->io::Result<()>{w.write_all(&v.to_le_bytes())}
fn put32<W:Write>(w:&mut W,v:u32)->io::Result<()>{w.write_all(&v.to_le_bytes())}
fn invalid(message:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,message)}

pub fn write_pcap_header<W:Write>(w:&mut W)->io::Result<()> {
    put32(w,0xA1B2C3D4)?;
    put16(w,2)?; put16(w,4)?;
    put32(w,0)?; put32(w,0)?;
    put32(w,PCAP_SNAPLEN)?;
    put32(w,PCAP_LINKTYPE)
}

pub fn write_pcap_packet<W:Write>(w:&mut W,r:&BlePacketRecord)->io::Result<()> {
    let p=&r.decoded.packet;
    let rf_channel=match p.channel{37=>0u8,38=>12u8,39=>39u8,_=>return Err(invalid("Invalid BLE channel"))};
    if !(5..=68).contains(&p.data.len()) || (p.data[1]&0x3f) as usize+5!=p.data.len(){return Err(invalid("Invalid BLE PDU length"));}
    let timestamp=r.received_at.duration_since(UNIX_EPOCH).map_err(|_|invalid("Invalid PCAP timestamp"))?;
    let seconds=u32::try_from(timestamp.as_secs()).map_err(|_|invalid("PCAP timestamp overflow"))?;
    let length=(10+4+p.data.len()) as u32;
    let signal_valid=(-127..=127).contains(&p.rssi_dbm);
    let signal=if signal_valid{p.rssi_dbm as i8}else{0};
    let mut flags=0x0001u16|0x0400;
    if signal_valid{flags|=0x0002;}
    if p.crc24_valid(){flags|=0x0800;}
    put32(w,seconds)?;
    put32(w,timestamp.subsec_micros())?;
    put32(w,length)?; put32(w,length)?;
    w.write_all(&[rf_channel,signal as u8,0,0])?;
    put32(w,0)?;
    put16(w,flags)?;
    put32(w,BLE_ADV_ACCESS_ADDRESS)?;
    w.write_all(&p.data)
}

pub fn write_pcap<'a,W:Write,I:IntoIterator<Item=&'a BlePacketRecord>>(w:&mut W,records:I)->io::Result<usize>{
    write_pcap_header(w)?;
    let mut count=0usize;
    for r in records{write_pcap_packet(w,r)?;count+=1;}
    w.flush()?;
    Ok(count)
}

#[cfg(test)]
mod pcap_tests {
    use super::*;
    use crate::ble::{BlePacket,BleDecodedPacket,crc24_ble};
    use std::time::{Duration,Instant};

    fn record(channel:u8)->BlePacketRecord {
        let mut data=vec![0,6,1,2,3,4,5,6];
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let packet=BlePacket{frame_id:1,queue_dropped:0,channel,flags:1,rssi_dbm:-65,receiver_metadata:34,data};
        BlePacketRecord{received_at:UNIX_EPOCH+Duration::new(1700000000,123456000),monotonic_time:Instant::now(),decoded:BleDecodedPacket::decode(&packet).unwrap()}
    }
    fn u16at(b:&[u8],n:usize)->u16{u16::from_le_bytes(b[n..n+2].try_into().unwrap())}
    fn u32at(b:&[u8],n:usize)->u32{u32::from_le_bytes(b[n..n+4].try_into().unwrap())}
    fn encode(r:&BlePacketRecord)->Vec<u8>{let mut b=Vec::new();write_pcap_packet(&mut b,r).unwrap();b}

    #[test] fn global_header(){let mut b=Vec::new();write_pcap_header(&mut b).unwrap();assert_eq!(b.len(),24);assert_eq!(u32at(&b,0),0xA1B2C3D4);assert_eq!(u16at(&b,4),2);assert_eq!(u16at(&b,6),4);assert_eq!(u32at(&b,16),65535);assert_eq!(u32at(&b,20),256);}
    #[test] fn timestamp(){let b=encode(&record(37));assert_eq!(u32at(&b,0),1700000000);assert_eq!(u32at(&b,4),123456);}
    #[test] fn packet_lengths(){let r=record(37);let b=encode(&r);let n=14+r.decoded.packet.data.len();assert_eq!(u32at(&b,8),n as u32);assert_eq!(u32at(&b,12),n as u32);assert_eq!(b.len(),16+n);}
    #[test] fn channel_mapping(){for (ch,rf) in [(37,0),(38,12),(39,39)]{assert_eq!(encode(&record(ch))[16],rf);}}
    #[test] fn signal_strength(){let b=encode(&record(37));assert_eq!(b[17] as i8,-65);assert_eq!(u16at(&b,24)&2,2);}
    #[test] fn unknown_signal(){let mut r=record(37);r.decoded.packet.rssi_dbm=-128;let b=encode(&r);assert_eq!(u16at(&b,24)&2,0);}
    #[test] fn access_address(){let b=encode(&record(37));assert_eq!(&b[26..30],&[0xD6,0xBE,0x89,0x8E]);}
    #[test] fn raw_pdu_preserved(){let r=record(37);let b=encode(&r);assert_eq!(&b[30..],r.decoded.packet.data.as_slice());}
    #[test] fn crc_flags(){let mut r=record(37);assert_eq!(u16at(&encode(&r),24),0x0C03);let n=r.decoded.packet.data.len();r.decoded.packet.data[n-1]^=1;assert_eq!(u16at(&encode(&r),24),0x0403);}
    #[test] fn empty_capture(){let mut b=Vec::new();assert_eq!(write_pcap(&mut b,std::iter::empty::<&BlePacketRecord>()).unwrap(),0);assert_eq!(b.len(),24);}
    #[test] fn multiple_packets(){let records=[record(37),record(38),record(39)];let mut b=Vec::new();assert_eq!(write_pcap(&mut b,records.iter()).unwrap(),3);assert_eq!(b.len(),24+3*41);}
    #[test] fn invalid_records(){let mut r=record(37);r.decoded.packet.channel=36;assert!(write_pcap_packet(&mut Vec::new(),&r).is_err());r.decoded.packet.channel=37;r.decoded.packet.data.clear();assert!(write_pcap_packet(&mut Vec::new(),&r).is_err());let mut r=record(37);r.received_at=UNIX_EPOCH-Duration::from_secs(1);assert!(write_pcap_packet(&mut Vec::new(),&r).is_err());}
}

pub const PACKET_CSV_HEADER:&str="timestamp_unix_us,frame_id,transmitter,advertiser,scanner,initiator,target,pdu_type,channel,frequency_mhz,rssi_dbm,payload_length,local_name,manufacturer_ids,service_uuids,service_data_uuids,crc_valid,crc_received,crc_calculated,rf_flags,receiver_metadata,queue_dropped,raw_hex,decode_errors";

fn csv_escape(value:&str)->String {
    if value.contains([',','"','\r','\n']) {format!("\"{}\"",value.replace('"',"\"\""))}else{value.to_owned()}
}

fn csv_row<W:Write>(w:&mut W,fields:&[String])->io::Result<()> {
    let row=fields.iter().map(|v|csv_escape(v)).collect::<Vec<_>>().join(",");
    write!(w,"{}\r\n",row)
}

fn export_hex(data:&[u8])->String {data.iter().map(|b|format!("{:02X}",b)).collect::<Vec<_>>().join(" ")}

pub fn write_packets_csv<'a,W:Write,I:IntoIterator<Item=&'a BlePacketRecord>>(w:&mut W,records:I)->io::Result<usize>{
    w.write_all(&[0xEF,0xBB,0xBF])?;
    write!(w,"{}\r\n",PACKET_CSV_HEADER)?;
    let mut count=0usize;
    for r in records {
        let d=&r.decoded;
        let p=&d.packet;
        let timestamp=r.received_at.duration_since(UNIX_EPOCH).map_err(|_|invalid("Invalid CSV timestamp"))?.as_micros();
        let address=|a:Option<crate::ble::BleAddress>|a.map(|v|v.to_string()).unwrap_or_default();
        let fields=vec![
            timestamp.to_string(),p.frame_id.to_string(),address(d.transmitter()),
            address(d.addresses.advertiser),address(d.addresses.scanner),address(d.addresses.initiator),address(d.addresses.target),
            d.header.pdu_type.name().to_owned(),p.channel.to_string(),p.frequency_mhz().to_string(),
            p.rssi_dbm.to_string(),d.header.payload_length.to_string(),
            d.local_name.as_ref().map(|n|csv_safe_text(&n.name)).unwrap_or_default(),
            d.manufacturers.iter().map(|m|format!("{:04X}",m.company_id)).collect::<Vec<_>>().join(";"),
            d.uuid_lists.iter().flat_map(|l|l.uuids.iter()).map(|u|u.to_string()).collect::<Vec<_>>().join(";"),
            d.service_data.iter().map(|v|v.uuid.to_string()).collect::<Vec<_>>().join(";"),
            d.crc_valid.to_string(),format!("{:06X}",d.crc_received),format!("{:06X}",d.crc_calculated),
            format!("{:02X}",p.flags),format!("{:02X}",p.receiver_metadata),p.queue_dropped.to_string(),
            export_hex(&p.data),d.errors.join("; "),
        ];
        csv_row(w,&fields)?;
        count+=1;
    }
    w.flush()?;
    Ok(count)
}


fn csv_safe_text(value:&str)->String {
    if value.trim_start().starts_with(['=','+','-','@']) || value.starts_with(['\t','\r','\n']) {format!("{}{}",char::from(39),value)}else{value.to_owned()}
}

#[cfg(test)]
mod csv_tests {
    use super::*;
    use crate::ble::{BlePacket,BleDecodedPacket,crc24_ble};
    use std::time::{Duration,Instant};

    fn record()->BlePacketRecord {
        let mut data=vec![0,6,1,2,3,4,5,6];
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let packet=BlePacket{frame_id:42,queue_dropped:0,channel:38,flags:1,rssi_dbm:-65,receiver_metadata:34,data};
        BlePacketRecord{received_at:UNIX_EPOCH+Duration::new(1700000000,123456000),monotonic_time:Instant::now(),decoded:BleDecodedPacket::decode(&packet).unwrap()}
    }
    fn encode(records:&[BlePacketRecord])->String{let mut b=Vec::new();assert_eq!(write_packets_csv(&mut b,records.iter()).unwrap(),records.len());String::from_utf8(b).unwrap()}
    #[test] fn plain_text(){assert_eq!(csv_escape("BLE Device"),"BLE Device");}
    #[test] fn comma_escape(){assert_eq!(csv_escape("A,B"),"\"A,B\"");}
    #[test] fn quote_escape(){assert_eq!(csv_escape("A\"B"),"\"A\"\"B\"");}
    #[test] fn newline_escape(){assert_eq!(csv_escape("A\nB"),"\"A\nB\"");assert_eq!(csv_escape("A\rB"),"\"A\rB\"");}
    #[test] fn unicode_text(){assert_eq!(csv_escape("Bluetooth \u{0422}\u{0435}\u{0441}\u{0442}"),"Bluetooth \u{0422}\u{0435}\u{0441}\u{0442}");}
    #[test] fn empty_capture(){let s=encode(&[]);assert!(s.starts_with("\u{FEFF}"));assert_eq!(s.lines().count(),1);assert!(s.ends_with("\r\n"));}
    #[test] fn header_columns(){assert_eq!(PACKET_CSV_HEADER.split(",").count(),24);}
    #[test] fn packet_columns(){let s=encode(&[record()]);let row=s.lines().nth(1).unwrap();assert_eq!(row.split(",").count(),24);}
    #[test] fn packet_fields(){let s=encode(&[record()]);let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(v[0],"1700000000123456");assert_eq!(v[1],"42");assert_eq!(v[2],"06:05:04:03:02:01");assert_eq!(v[7],"ADV_IND");assert_eq!(v[8],"38");assert_eq!(v[9],"2426");assert_eq!(v[10],"-65");assert_eq!(v[16],"true");assert_eq!(v[17],v[18]);}
    #[test] fn raw_hex_preserved(){let r=record();let raw=export_hex(&r.decoded.packet.data);let s=encode(&[r]);assert_eq!(s.lines().nth(1).unwrap().split(",").nth(22).unwrap(),raw);}
    #[test] fn multiple_packets(){assert_eq!(encode(&[record(),record(),record()]).lines().count(),4);}
    #[test] fn formula_protection(){for v in ["=1+1","+1","-1","@SUM(A1)","  =1","\t=1"]{assert!(csv_safe_text(v).starts_with(char::from(39)));}assert_eq!(csv_safe_text("BLE Sensor"),"BLE Sensor");}
    #[test] fn invalid_timestamp(){let mut r=record();r.received_at=UNIX_EPOCH-Duration::from_secs(1);assert!(write_packets_csv(&mut Vec::new(),[&r]).is_err());}
}

pub const DEVICE_CSV_HEADER:&str="mac_address,address_type,local_name,active,first_seen_ago_s,last_seen_ago_s,packet_count,rssi_current_dbm,rssi_min_dbm,rssi_max_dbm,rssi_average_dbm,rssi_ema_dbm,ch37_packets,ch38_packets,ch39_packets,manufacturer_ids,manufacturer_names,service_uuids,solicitation_uuids,service_data_uuids,advertising_flags,tx_power_dbm,appearance,advertising_interval_ms,last_pdu_type,last_raw_hex";

pub fn write_devices_csv<W:Write>(w:&mut W,database:&crate::ble_devices::BleDeviceDatabase,now:std::time::Instant)->io::Result<usize>{
    w.write_all(&[0xEF,0xBB,0xBF])?;
    write!(w,"{}\r\n",DEVICE_CSV_HEADER)?;
    let mut devices:Vec<_>=database.devices.values().collect();
    devices.sort_by_key(|d|(d.address.to_string(),format!("{:?}",d.address.address_type)));
    let mut count=0usize;
    for d in devices {
        let m=&d.metadata;
        let fields=vec![
            d.address.to_string(),format!("{:?}",d.address.address_type),
            d.display_name().map(csv_safe_text).unwrap_or_default(),
            d.is_active(now,database.limits().active_timeout).to_string(),
            format!("{:.3}",now.saturating_duration_since(d.first_seen).as_secs_f64()),
            format!("{:.3}",now.saturating_duration_since(d.last_seen).as_secs_f64()),
            d.packet_count.to_string(),d.rssi_current.to_string(),d.rssi_min.to_string(),d.rssi_max.to_string(),
            format!("{:.2}",d.rssi_average()),format!("{:.2}",d.rssi_ema),
            d.channel_counts[0].to_string(),d.channel_counts[1].to_string(),d.channel_counts[2].to_string(),
            m.manufacturers.keys().map(|id|format!("{:04X}",id)).collect::<Vec<_>>().join(";"),
            m.manufacturers.keys().map(|id|crate::ble::company_name(*id).unwrap_or("Unknown")).collect::<Vec<_>>().join(";"),
            m.service_uuids.values().map(|u|u.to_string()).collect::<Vec<_>>().join(";"),
            m.solicitation_uuids.values().map(|u|u.to_string()).collect::<Vec<_>>().join(";"),
            m.service_data.values().map(|v|v.uuid.to_string()).collect::<Vec<_>>().join(";"),
            m.flags.as_ref().map(|v|format!("{:02X}",v.raw)).unwrap_or_default(),
            m.tx_power_dbm.map(|v|v.to_string()).unwrap_or_default(),
            m.appearance.map(|v|format!("{:04X}",v)).unwrap_or_default(),
            m.advertising_interval_ms().map(|v|format!("{:.3}",v)).unwrap_or_default(),
            d.last_packet.header.pdu_type.name().to_owned(),export_hex(&d.last_packet.packet.data),
        ];
        csv_row(w,&fields)?;
        count+=1;
    }
    w.flush()?;
    Ok(count)
}

#[cfg(test)]
mod device_csv_tests {
    use super::*;
    use crate::ble::{BlePacket,BleDecodedPacket,crc24_ble};
    use crate::ble_devices::BleDeviceDatabase;
    use std::time::{Duration,Instant};

    fn packet(mac:u8,channel:u8,rssi:i16)->BleDecodedPacket {
        let mut data=vec![0,6,mac,2,3,4,5,6];
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        BleDecodedPacket::decode(&BlePacket{frame_id:1,queue_dropped:0,channel,flags:1,rssi_dbm:rssi,receiver_metadata:34,data}).unwrap()
    }
    fn encode(db:&BleDeviceDatabase,now:Instant)->String {
        let mut b=Vec::new();
        assert_eq!(write_devices_csv(&mut b,db,now).unwrap(),db.len());
        String::from_utf8(b).unwrap()
    }
    #[test] fn empty_database(){let s=encode(&BleDeviceDatabase::new(),Instant::now());assert!(s.starts_with("\u{FEFF}"));assert_eq!(s.lines().count(),1);}
    #[test] fn header_columns(){assert_eq!(DEVICE_CSV_HEADER.split(",").count(),26);}
    #[test] fn device_columns(){let now=Instant::now();let mut db=BleDeviceDatabase::new();db.ingest(&packet(1,37,-60),now);assert_eq!(encode(&db,now).lines().nth(1).unwrap().split(",").count(),26);}
    #[test] fn address_fields(){let now=Instant::now();let mut db=BleDeviceDatabase::new();db.ingest(&packet(1,37,-60),now);let s=encode(&db,now);let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(v[0],"06:05:04:03:02:01");assert_eq!(v[1],"Public");}
    #[test] fn sorted_addresses(){let now=Instant::now();let mut db=BleDeviceDatabase::new();for mac in [3,1,2]{db.ingest(&packet(mac,37,-60),now);}let s=encode(&db,now);let rows:Vec<_>=s.lines().skip(1).collect();assert!(rows[0].starts_with("06:05:04:03:02:01,"));assert!(rows[1].starts_with("06:05:04:03:02:02,"));assert!(rows[2].starts_with("06:05:04:03:02:03,"));}
    #[test] fn rssi_statistics(){let now=Instant::now();let mut db=BleDeviceDatabase::new();db.ingest(&packet(1,37,-60),now);db.ingest(&packet(1,38,-80),now);let s=encode(&db,now);let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(&v[6..12],&["2","-80","-80","-60","-70.00","-64.00"]);}
    #[test] fn channel_counts(){let now=Instant::now();let mut db=BleDeviceDatabase::new();for ch in [37,37,38,39]{db.ingest(&packet(1,ch,-60),now);}let s=encode(&db,now);let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(&v[12..15],&["2","1","1"]);}
    #[test] fn active_state(){let now=Instant::now();let mut db=BleDeviceDatabase::new();db.ingest(&packet(1,37,-60),now);assert_eq!(encode(&db,now).lines().nth(1).unwrap().split(",").nth(3),Some("true"));assert_eq!(encode(&db,now+Duration::from_secs(31)).lines().nth(1).unwrap().split(",").nth(3),Some("false"));}
    #[test] fn relative_timestamps(){let now=Instant::now();let mut db=BleDeviceDatabase::new();db.ingest(&packet(1,37,-60),now);db.ingest(&packet(1,38,-60),now+Duration::from_secs(2));let s=encode(&db,now+Duration::from_secs(5));let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(&v[4..6],&["5.000","3.000"]);}
    #[test] fn last_raw_packet(){let now=Instant::now();let mut db=BleDeviceDatabase::new();let p=packet(1,39,-70);db.ingest(&p,now);let s=encode(&db,now);let v:Vec<_>=s.lines().nth(1).unwrap().split(",").collect();assert_eq!(v[24],"ADV_IND");assert_eq!(v[25],export_hex(&p.packet.data));}
}
