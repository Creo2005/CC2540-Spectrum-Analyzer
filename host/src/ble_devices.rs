use crate::ble::{BleAddress,BleDecodedPacket,BlePduType};
use std::collections::{HashMap,VecDeque};
use std::time::Instant;

pub const RSSI_HISTORY_CAPACITY: usize = 256;
pub const RSSI_EMA_ALPHA: f64 = 0.2;

#[derive(Debug,Clone)]
pub struct BleRssiSample {
    pub time: Instant,
    pub channel: u8,
    pub rssi_dbm: i16,
}

#[derive(Debug,Clone)]
pub struct BleDevice {
    pub address: BleAddress,
    pub first_seen: Instant,
    pub last_seen: Instant,
    pub packet_count: u64,
    pub rssi_current: i16,
    pub rssi_min: i16,
    pub rssi_max: i16,
    pub rssi_sum: i64,
    pub rssi_ema: f64,
    pub rssi_history: VecDeque<BleRssiSample>,
    pub channel_counts: [u64;3],
    pub pdu_counts: HashMap<BlePduType,u64>,
    pub last_packet: BleDecodedPacket,
    pub metadata: BleDeviceMetadata,
}

impl BleDevice {
    fn new(address:BleAddress,p:&BleDecodedPacket,now:Instant) -> Self {
        let rssi = p.packet.rssi_dbm;
        let mut d = Self {
            address,first_seen:now,last_seen:now,packet_count:0,
            rssi_current:rssi,rssi_min:rssi,rssi_max:rssi,rssi_sum:0,rssi_ema:rssi as f64,
            rssi_history:VecDeque::with_capacity(RSSI_HISTORY_CAPACITY),
            channel_counts:[0;3],pdu_counts:HashMap::new(),last_packet:p.clone(),
            metadata:BleDeviceMetadata::default(),
        };
        d.update(p,now);
        d
    }

    fn update(&mut self,p:&BleDecodedPacket,now:Instant) {
        let rssi = p.packet.rssi_dbm;
        self.first_seen = self.first_seen.min(now);
        self.last_seen = self.last_seen.max(now);
        self.packet_count += 1;
        self.rssi_current = rssi;
        self.rssi_min = self.rssi_min.min(rssi);
        self.rssi_max = self.rssi_max.max(rssi);
        self.rssi_sum += rssi as i64;
        self.rssi_ema += RSSI_EMA_ALPHA * (rssi as f64-self.rssi_ema);
        if self.rssi_history.len() >= RSSI_HISTORY_CAPACITY { self.rssi_history.pop_front(); }
        self.rssi_history.push_back(BleRssiSample { time:now,channel:p.packet.channel,rssi_dbm:rssi });
        if (37..=39).contains(&p.packet.channel) { self.channel_counts[(p.packet.channel-37) as usize] += 1; }
        *self.pdu_counts.entry(p.header.pdu_type).or_insert(0) += 1;
        self.metadata.update(p);
        self.last_packet = p.clone();
    }

    pub fn rssi_average(&self) -> f64 {
        self.rssi_sum as f64 / self.packet_count.max(1) as f64
    }
}

#[derive(Debug,Default,Clone)]
pub struct BleDeviceDatabase {
    pub devices: HashMap<BleAddress,BleDevice>,
    pub accepted_packets: u64,
    pub rejected_crc: u64,
    pub rejected_address: u64,
    limits: BleDatabaseLimits,
    last_cleanup: Option<Instant>,
    pub expired_devices: u64,
    pub evicted_devices: u64,
}

impl BleDeviceDatabase {
    pub fn new() -> Self { Self::default() }

    pub fn ingest(&mut self,p:&BleDecodedPacket,now:Instant) -> Option<BleAddress> {
        if !p.crc_valid { self.rejected_crc += 1; return None; }
        let Some(address) = p.transmitter() else { self.rejected_address += 1; return None; };
        self.maintenance(now);
        self.ensure_capacity(address,now);
        self.accepted_packets += 1;
        match self.devices.entry(address) {
            std::collections::hash_map::Entry::Occupied(mut e) => e.get_mut().update(p,now),
            std::collections::hash_map::Entry::Vacant(e) => { e.insert(BleDevice::new(address,p,now)); }
        }
        Some(address)
    }

    pub fn len(&self) -> usize { self.devices.len() }
    pub fn is_empty(&self) -> bool { self.devices.is_empty() }
    pub fn get(&self,address:&BleAddress) -> Option<&BleDevice> { self.devices.get(address) }
    pub fn clear(&mut self) { *self = Self::with_limits(self.limits); }
}

#[cfg(test)]
mod database_tests {
    use super::*;
    use crate::ble::{BlePacket,BleAddressType,crc24_ble};
    use std::time::Duration;

    fn make_packet(kind:u8,payload:&[u8],channel:u8,rssi:i16,id:u32) -> BleDecodedPacket {
        let mut data=vec![kind,payload.len() as u8];
        data.extend_from_slice(payload);
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let p=BlePacket { frame_id:id,queue_dropped:0,channel,flags:1,rssi_dbm:rssi,receiver_metadata:0,data };
        BleDecodedPacket::decode(&p).unwrap()
    }

    fn adv(channel:u8,rssi:i16,id:u32) -> BleDecodedPacket {
        make_packet(0,&[1,2,3,4,5,6],channel,rssi,id)
    }

    #[test]
    fn new_device() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        let d=db.get(&a).unwrap();
        assert_eq!(db.len(),1);
        assert_eq!(d.packet_count,1);
        assert_eq!(d.rssi_current,-60);
        assert_eq!(d.first_seen,now);
        assert_eq!(d.last_seen,now);
        assert_eq!(db.accepted_packets,1);
    }

    #[test]
    fn repeated_packet() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        db.ingest(&adv(38,-50,2),now);
        assert_eq!(db.len(),1);
        assert_eq!(db.get(&a).unwrap().packet_count,2);
        assert_eq!(db.accepted_packets,2);
    }

    #[test]
    fn multiple_devices() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        let b=db.ingest(&make_packet(0,&[7,8,9,10,11,12],38,-40,2),now).unwrap();
        assert_ne!(a,b);
        assert_eq!(db.len(),2);
        assert_eq!(db.get(&a).unwrap().rssi_current,-60);
        assert_eq!(db.get(&b).unwrap().rssi_current,-40);
    }

    #[test]
    fn address_type_identity() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        let b=db.ingest(&make_packet(0x40,&[1,2,3,4,5,6],37,-60,2),now).unwrap();
        assert_eq!(a.bytes,b.bytes);
        assert_eq!(a.address_type,BleAddressType::Public);
        assert_eq!(b.address_type,BleAddressType::NonResolvablePrivate);
        assert_eq!(db.len(),2);
    }

    #[test]
    fn rssi_statistics() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        db.ingest(&adv(38,-40,2),now);
        db.ingest(&adv(39,-80,3),now);
        let d=db.get(&a).unwrap();
        assert_eq!(d.rssi_current,-80);
        assert_eq!(d.rssi_min,-80);
        assert_eq!(d.rssi_max,-40);
        assert_eq!(d.rssi_average(),-60.0);
        assert!((d.rssi_ema-(-60.8)).abs()<0.000001);
    }

    #[test]
    fn rssi_history_limit() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,0),now).unwrap();
        for i in 1..300u32 { db.ingest(&adv(37,-60,i),now+Duration::from_millis(i as u64)); }
        let d=db.get(&a).unwrap();
        assert_eq!(d.packet_count,300);
        assert_eq!(d.rssi_history.len(),RSSI_HISTORY_CAPACITY);
        assert_eq!(d.rssi_history.front().unwrap().time,now+Duration::from_millis(44));
        assert_eq!(d.rssi_history.back().unwrap().time,now+Duration::from_millis(299));
    }

    #[test]
    fn channel_counters() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        db.ingest(&adv(38,-60,2),now);
        db.ingest(&adv(39,-60,3),now);
        db.ingest(&adv(37,-60,4),now);
        assert_eq!(db.get(&a).unwrap().channel_counts,[2,1,1]);
    }

    #[test]
    fn pdu_counters() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        db.ingest(&make_packet(4,&[1,2,3,4,5,6],38,-60,2),now);
        db.ingest(&adv(39,-60,3),now);
        let d=db.get(&a).unwrap();
        assert_eq!(d.pdu_counts.get(&BlePduType::AdvInd),Some(&2));
        assert_eq!(d.pdu_counts.get(&BlePduType::ScanRsp),Some(&1));
    }

    #[test]
    fn reject_invalid_crc() {
        let mut db=BleDeviceDatabase::new();
        let mut p=adv(37,-60,1).packet;
        let last=p.data.len()-1;
        p.data[last]^=1;
        let d=BleDecodedPacket::decode(&p).unwrap();
        assert!(db.ingest(&d,Instant::now()).is_none());
        assert_eq!(db.rejected_crc,1);
        assert_eq!(db.accepted_packets,0);
        assert!(db.is_empty());
    }

    #[test]
    fn reject_unknown_address() {
        let mut db=BleDeviceDatabase::new();
        let p=make_packet(15,&[1,2,3],37,-60,1);
        assert!(db.ingest(&p,Instant::now()).is_none());
        assert_eq!(db.rejected_address,1);
        assert!(db.is_empty());
    }

    #[test]
    fn transmitter_role() {
        let mut db=BleDeviceDatabase::new();
        let p=make_packet(3,&[1,2,3,4,5,6,7,8,9,10,11,12],37,-35,1);
        let a=db.ingest(&p,Instant::now()).unwrap();
        assert_eq!(Some(a),p.addresses.scanner);
        assert!(db.get(&p.addresses.advertiser.unwrap()).is_none());
        assert_eq!(db.get(&a).unwrap().rssi_current,-35);
    }

    #[test]
    fn first_last_seen() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        db.ingest(&adv(38,-50,2),now+Duration::from_secs(10));
        let d=db.get(&a).unwrap();
        assert_eq!(d.first_seen,now);
        assert_eq!(d.last_seen,now+Duration::from_secs(10));
    }

    #[test]
    fn last_packet() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(37,-60,1),now).unwrap();
        let p=adv(39,-45,2);
        db.ingest(&p,now);
        assert_eq!(db.get(&a).unwrap().last_packet,p);
    }

    #[test]
    fn clear_database() {
        let mut db=BleDeviceDatabase::new();
        db.ingest(&adv(37,-60,1),Instant::now());
        db.clear();
        assert!(db.is_empty());
        assert_eq!(db.accepted_packets,0);
        assert_eq!(db.rejected_crc,0);
        assert_eq!(db.rejected_address,0);
    }
}

#[derive(Debug,Clone,Default)]
pub struct BleDeviceMetadata {
    pub local_name: Option<crate::ble::BleLocalName>,
    pub manufacturers: std::collections::BTreeMap<u16,Vec<u8>>,
    pub service_uuids: std::collections::BTreeMap<[u8;16],crate::ble::BleUuid>,
    pub solicitation_uuids: std::collections::BTreeMap<[u8;16],crate::ble::BleUuid>,
    pub service_data: std::collections::BTreeMap<[u8;16],crate::ble::BleServiceData>,
    pub flags: Option<crate::ble::BleAdvertisingFlags>,
    pub tx_power_dbm: Option<i8>,
    pub appearance: Option<u16>,
    pub advertising_interval_units: Option<u16>,
}

impl BleDeviceMetadata {
    pub fn update(&mut self,p:&BleDecodedPacket) {
        if !p.crc_valid { return; }
        if let Some(n)=&p.local_name {
            if n.valid_utf8 && !n.raw.is_empty() {
                let replace=self.local_name.as_ref().is_none_or(|old| n.complete || (!old.complete && n.raw.len()>=old.raw.len()));
                if replace { self.local_name=Some(n.clone()); }
            }
        }
        for m in &p.manufacturers {
            if self.manufacturers.contains_key(&m.company_id) || self.manufacturers.len()<64 {
                self.manufacturers.insert(m.company_id,m.data.clone());
            }
        }
        for list in &p.uuid_lists {
            let target=if list.solicitation { &mut self.solicitation_uuids } else { &mut self.service_uuids };
            for &uuid in &list.uuids {
                let key=uuid.canonical();
                if target.contains_key(&key) || target.len()<128 { target.insert(key,uuid); }
            }
        }
        for item in &p.service_data {
            let key=item.uuid.canonical();
            if self.service_data.contains_key(&key) || self.service_data.len()<128 {
                self.service_data.insert(key,item.clone());
            }
        }
        if p.flags.is_some() { self.flags=p.flags; }
        if p.tx_power_dbm.is_some() { self.tx_power_dbm=p.tx_power_dbm; }
        if p.appearance.is_some() { self.appearance=p.appearance; }
        if p.advertising_interval_units.is_some() { self.advertising_interval_units=p.advertising_interval_units; }
    }

    pub fn advertising_interval_ms(&self) -> Option<f64> {
        self.advertising_interval_units.map(|v|v as f64*0.625)
    }

    pub fn display_name(&self) -> Option<&str> {
        self.local_name.as_ref().map(|n|n.name.as_str())
    }
}

impl BleDevice {
    pub fn display_name(&self) -> Option<&str> { self.metadata.display_name() }

    pub fn brand_hint(&self) -> Option<&'static str> {
        let n = self.metadata.local_name.as_ref()?;
        if !n.complete || !n.valid_utf8 { return None; }
        crate::vendor::brand_hint(&n.name)
    }

    pub fn vendor_label(&self) -> String {
        self.vendor_entry().1
    }

    fn vendor_entry(&self) -> (u8, String) {
        if let Some(hint) = self.brand_hint() { return (0, format!("{hint} (name)")); }
        let names: Vec<_> = self.metadata.manufacturers.keys().filter_map(|id| crate::vendor::company(*id)).collect();
        if !names.is_empty() { return (0, names.join(" / ")); }
        if let Some(owner) = crate::vendor::owner(self.address) { return (0, format!("{owner} (MAC)")); }
        match self.metadata.manufacturers.keys().next() {
            Some(id) => (1, format!("ID 0x{id:04X}")),
            None => (2, "-".into()),
        }
    }
}

#[cfg(test)]
mod metadata_accumulation_tests {
    use super::*;
    use crate::ble::{BlePacket,BleUuid,BleUuidList,BleManufacturerData,BleServiceData,crc24_ble};

    fn packet(kind:u8,addr:[u8;6],ad:&[u8]) -> BleDecodedPacket {
        let mut data=vec![kind,(6+ad.len()) as u8];
        data.extend_from_slice(&addr);
        data.extend_from_slice(ad);
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let p=BlePacket { frame_id:1,queue_dropped:0,channel:37,flags:1,rssi_dbm:-60,receiver_metadata:0,data };
        BleDecodedPacket::decode(&p).unwrap()
    }

    fn adv(ad:&[u8]) -> BleDecodedPacket { packet(0,[1,2,3,4,5,6],ad) }

    #[test]
    fn name_persistence() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let p=packet(4,[1,2,3,4,5,6],&[5,9,84,69,83,84]);
        let a=db.ingest(&p,now).unwrap();
        db.ingest(&adv(&[2,1,6]),now);
        assert_eq!(db.get(&a).unwrap().display_name(),Some("TEST"));
    }

    #[test]
    fn complete_name_priority() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,8,65,66]));
        m.update(&adv(&[5,9,65,66,67,68]));
        m.update(&adv(&[6,8,65,66,67,68,69]));
        assert_eq!(m.display_name(),Some("ABCD"));
        assert!(m.local_name.unwrap().complete);
    }

    #[test]
    fn complete_name_update() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[4,9,79,76,68]));
        m.update(&adv(&[4,9,78,69,87]));
        assert_eq!(m.display_name(),Some("NEW"));
    }

    #[test]
    fn invalid_utf8_ignored() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,9,65,66]));
        m.update(&adv(&[3,9,255,254]));
        assert_eq!(m.display_name(),Some("AB"));
    }

    #[test]
    fn manufacturer_accumulation() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[4,255,76,0,1]));
        m.update(&adv(&[4,255,6,0,2]));
        m.update(&adv(&[]));
        assert_eq!(m.manufacturers.len(),2);
        assert_eq!(m.manufacturers.get(&76).unwrap(),&vec![1]);
        assert_eq!(m.manufacturers.get(&6).unwrap(),&vec![2]);
    }

    #[test]
    fn manufacturer_update() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[4,255,76,0,1]));
        m.update(&adv(&[5,255,76,0,2,3]));
        assert_eq!(m.manufacturers.len(),1);
        assert_eq!(m.manufacturers.get(&76).unwrap(),&vec![2,3]);
    }

    #[test]
    fn uuid_accumulation() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,3,15,24]));
        m.update(&adv(&[3,3,10,24]));
        m.update(&adv(&[3,2,15,24]));
        assert_eq!(m.service_uuids.len(),2);
        assert!(m.service_uuids.contains_key(&BleUuid::U16(0x180F).canonical()));
        assert!(m.service_uuids.contains_key(&BleUuid::U16(0x180A).canonical()));
    }

    #[test]
    fn uuid_normalization() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,3,15,24]));
        m.update(&adv(&[5,5,15,24,0,0]));
        let mut data=vec![17,7];
        let mut uuid=BleUuid::U16(0x180F).canonical();
        uuid.reverse();
        data.extend_from_slice(&uuid);
        m.update(&adv(&data));
        assert_eq!(m.service_uuids.len(),1);
    }

    #[test]
    fn solicitation_separation() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,3,15,24,3,20,15,24]));
        assert_eq!(m.service_uuids.len(),1);
        assert_eq!(m.solicitation_uuids.len(),1);
    }

    #[test]
    fn service_data_update() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[4,22,170,254,1]));
        m.update(&adv(&[5,22,170,254,2,3]));
        m.update(&adv(&[]));
        let key=BleUuid::U16(0xFEAA).canonical();
        assert_eq!(m.service_data.len(),1);
        assert_eq!(m.service_data.get(&key).unwrap().data,vec![2,3]);
    }

    #[test]
    fn scalar_metadata_persistence() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[2,1,6,2,10,236,3,25,193,3,3,26,160,0]));
        m.update(&adv(&[]));
        assert_eq!(m.flags.unwrap().raw,6);
        assert_eq!(m.tx_power_dbm,Some(-20));
        assert_eq!(m.appearance,Some(0x03C1));
        assert_eq!(m.advertising_interval_ms(),Some(100.0));
        m.update(&adv(&[2,10,246]));
        assert_eq!(m.tx_power_dbm,Some(-10));
        assert_eq!(m.appearance,Some(0x03C1));
    }

    #[test]
    fn crc_rejection() {
        let mut m=BleDeviceMetadata::default();
        m.update(&adv(&[3,9,65,66]));
        let mut p=adv(&[3,9,67,68]).packet;
        let last=p.data.len()-1;
        p.data[last]^=1;
        let d=BleDecodedPacket::decode(&p).unwrap();
        m.update(&d);
        assert_eq!(m.display_name(),Some("AB"));
    }

    #[test]
    fn metadata_capacity() {
        let mut m=BleDeviceMetadata::default();
        for i in 0..200u16 {
            let mut p=adv(&[]);
            p.manufacturers.push(BleManufacturerData { company_id:i,data:vec![1] });
            p.uuid_lists.push(BleUuidList { ad_type:3,complete:Some(true),solicitation:false,uuids:vec![BleUuid::U16(i)] });
            p.uuid_lists.push(BleUuidList { ad_type:20,complete:None,solicitation:true,uuids:vec![BleUuid::U16(i)] });
            p.service_data.push(BleServiceData { uuid:BleUuid::U16(i),data:vec![1] });
            m.update(&p);
        }
        assert_eq!(m.manufacturers.len(),64);
        assert_eq!(m.service_uuids.len(),128);
        assert_eq!(m.solicitation_uuids.len(),128);
        assert_eq!(m.service_data.len(),128);
        m.update(&adv(&[4,255,0,0,99]));
        assert_eq!(m.manufacturers.get(&0).unwrap(),&vec![99]);
    }

    #[test]
    fn device_metadata_isolation() {
        let mut db=BleDeviceDatabase::new();
        let now=Instant::now();
        let a=db.ingest(&adv(&[2,9,65]),now).unwrap();
        let b=db.ingest(&packet(0,[7,8,9,10,11,12],&[2,9,66]),now).unwrap();
        assert_eq!(db.get(&a).unwrap().display_name(),Some("A"));
        assert_eq!(db.get(&b).unwrap().display_name(),Some("B"));
    }
}

pub const DEFAULT_MAX_DEVICES: usize = 4096;
pub const DEFAULT_ACTIVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub const DEFAULT_DEVICE_TTL: std::time::Duration = std::time::Duration::from_secs(1800);
pub const DEFAULT_CLEANUP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Debug,Clone,Copy)]
pub struct BleDatabaseLimits {
    pub max_devices: usize,
    pub active_timeout: std::time::Duration,
    pub device_ttl: std::time::Duration,
    pub cleanup_interval: std::time::Duration,
}

impl Default for BleDatabaseLimits {
    fn default() -> Self {
        Self { max_devices:DEFAULT_MAX_DEVICES,active_timeout:DEFAULT_ACTIVE_TIMEOUT,device_ttl:DEFAULT_DEVICE_TTL,cleanup_interval:DEFAULT_CLEANUP_INTERVAL }
    }
}

impl BleDevice {
    pub fn age(&self,now:Instant) -> std::time::Duration { now.saturating_duration_since(self.first_seen) }
    pub fn idle_time(&self,now:Instant) -> std::time::Duration { now.saturating_duration_since(self.last_seen) }
    pub fn is_active(&self,now:Instant,timeout:std::time::Duration) -> bool { self.idle_time(now)<timeout }
}

impl BleDeviceDatabase {
    pub fn with_limits(mut limits:BleDatabaseLimits) -> Self {
        limits.max_devices=limits.max_devices.max(1);
        limits.device_ttl=limits.device_ttl.max(limits.active_timeout);
        Self { limits,..Self::default() }
    }

    pub fn limits(&self) -> BleDatabaseLimits { self.limits }

    pub fn active_count(&self,now:Instant) -> usize {
        self.devices.values().filter(|d|d.is_active(now,self.limits.active_timeout)).count()
    }

    pub fn inactive_count(&self,now:Instant) -> usize {
        self.devices.len()-self.active_count(now)
    }

    pub fn prune_expired(&mut self,now:Instant) -> usize {
        let before=self.devices.len();
        let ttl=self.limits.device_ttl;
        self.devices.retain(|_,d|d.idle_time(now)<ttl);
        let removed=before-self.devices.len();
        self.expired_devices+=removed as u64;
        self.last_cleanup=Some(now);
        removed
    }

    pub fn maintenance(&mut self,now:Instant) -> usize {
        if self.last_cleanup.is_none_or(|last|now.saturating_duration_since(last)>=self.limits.cleanup_interval) {
            self.prune_expired(now)
        } else { 0 }
    }

    fn ensure_capacity(&mut self,address:BleAddress,now:Instant) {
        if self.devices.contains_key(&address) { return; }
        if self.devices.len()>=self.limits.max_devices { self.prune_expired(now); }
        while self.devices.len()>=self.limits.max_devices {
            let oldest=self.devices.iter().min_by_key(|(_,d)|(d.last_seen,d.first_seen)).map(|(a,_)|*a);
            if let Some(a)=oldest {
                self.devices.remove(&a);
                self.evicted_devices+=1;
            } else { break; }
        }
    }
}

#[cfg(test)]
mod lifetime_tests {
    use super::*;
    use crate::ble::{BlePacket,crc24_ble};
    use std::time::Duration;

    fn packet(id:u32) -> BleDecodedPacket {
        let b=id.to_le_bytes();
        let mut data=vec![0,6,b[0],b[1],b[2],b[3],0x12,0x34];
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let p=BlePacket { frame_id:id,queue_dropped:0,channel:37,flags:1,rssi_dbm:-60,receiver_metadata:0,data };
        BleDecodedPacket::decode(&p).unwrap()
    }

    fn limits(max_devices:usize) -> BleDatabaseLimits {
        BleDatabaseLimits { max_devices,active_timeout:Duration::from_secs(10),device_ttl:Duration::from_secs(60),cleanup_interval:Duration::from_secs(5) }
    }

    #[test]
    fn default_limits() {
        let l=BleDeviceDatabase::new().limits();
        assert_eq!(l.max_devices,4096);
        assert_eq!(l.active_timeout,Duration::from_secs(30));
        assert_eq!(l.device_ttl,Duration::from_secs(1800));
        assert_eq!(l.cleanup_interval,Duration::from_secs(5));
    }

    #[test]
    fn custom_limits() {
        let db=BleDeviceDatabase::with_limits(limits(100));
        assert_eq!(db.limits().max_devices,100);
        assert_eq!(db.limits().active_timeout,Duration::from_secs(10));
        assert_eq!(db.limits().device_ttl,Duration::from_secs(60));
    }

    #[test]
    fn limit_normalization() {
        let mut l=limits(0);
        l.device_ttl=Duration::from_secs(1);
        let db=BleDeviceDatabase::with_limits(l);
        assert_eq!(db.limits().max_devices,1);
        assert_eq!(db.limits().device_ttl,Duration::from_secs(10));
    }

    #[test]
    fn active_timeout() {
        let mut db=BleDeviceDatabase::with_limits(limits(10));
        let t=Instant::now();
        let a=db.ingest(&packet(1),t).unwrap();
        let d=db.get(&a).unwrap();
        assert!(d.is_active(t+Duration::from_secs(9),db.limits().active_timeout));
        assert!(!d.is_active(t+Duration::from_secs(10),db.limits().active_timeout));
        assert_eq!(d.age(t+Duration::from_secs(20)),Duration::from_secs(20));
    }

    #[test]
    fn active_counters() {
        let mut db=BleDeviceDatabase::with_limits(limits(10));
        let t=Instant::now();
        db.ingest(&packet(1),t);
        db.ingest(&packet(2),t+Duration::from_secs(8));
        let now=t+Duration::from_secs(12);
        assert_eq!(db.active_count(now),1);
        assert_eq!(db.inactive_count(now),1);
    }

    #[test]
    fn device_expiration() {
        let mut db=BleDeviceDatabase::with_limits(limits(10));
        let t=Instant::now();
        db.ingest(&packet(1),t);
        assert_eq!(db.prune_expired(t+Duration::from_secs(59)),0);
        assert_eq!(db.prune_expired(t+Duration::from_secs(60)),1);
        assert_eq!(db.expired_devices,1);
        assert!(db.is_empty());
    }

    #[test]
    fn device_refresh() {
        let mut db=BleDeviceDatabase::with_limits(limits(10));
        let t=Instant::now();
        let a=db.ingest(&packet(1),t).unwrap();
        db.ingest(&packet(1),t+Duration::from_secs(50));
        assert_eq!(db.prune_expired(t+Duration::from_secs(60)),0);
        assert_eq!(db.get(&a).unwrap().packet_count,2);
        assert_eq!(db.prune_expired(t+Duration::from_secs(110)),1);
    }

    #[test]
    fn cleanup_interval() {
        let mut l=limits(10);
        l.cleanup_interval=Duration::from_secs(70);
        let mut db=BleDeviceDatabase::with_limits(l);
        let t=Instant::now();
        db.ingest(&packet(1),t);
        assert_eq!(db.maintenance(t+Duration::from_secs(60)),0);
        assert_eq!(db.len(),1);
        assert_eq!(db.maintenance(t+Duration::from_secs(70)),1);
    }

    #[test]
    fn capacity_eviction() {
        let mut db=BleDeviceDatabase::with_limits(limits(2));
        let t=Instant::now();
        let a=db.ingest(&packet(1),t).unwrap();
        let b=db.ingest(&packet(2),t+Duration::from_secs(1)).unwrap();
        let c=db.ingest(&packet(3),t+Duration::from_secs(2)).unwrap();
        assert_eq!(db.len(),2);
        assert!(db.get(&a).is_none());
        assert!(db.get(&b).is_some() && db.get(&c).is_some());
        assert_eq!(db.evicted_devices,1);
        assert_eq!(db.expired_devices,0);
    }

    #[test]
    fn existing_device_update() {
        let mut db=BleDeviceDatabase::with_limits(limits(2));
        let t=Instant::now();
        let a=db.ingest(&packet(1),t).unwrap();
        db.ingest(&packet(2),t+Duration::from_secs(1));
        db.ingest(&packet(1),t+Duration::from_secs(2));
        assert_eq!(db.len(),2);
        assert_eq!(db.evicted_devices,0);
        assert_eq!(db.get(&a).unwrap().packet_count,2);
        db.ingest(&packet(3),t+Duration::from_secs(3));
        assert!(db.get(&a).is_some());
        assert_eq!(db.evicted_devices,1);
    }

    #[test]
    fn expired_before_eviction() {
        let mut db=BleDeviceDatabase::with_limits(limits(2));
        let t=Instant::now();
        db.ingest(&packet(1),t);
        let b=db.ingest(&packet(2),t+Duration::from_secs(30)).unwrap();
        db.ingest(&packet(3),t+Duration::from_secs(61));
        assert_eq!(db.len(),2);
        assert_eq!(db.expired_devices,1);
        assert_eq!(db.evicted_devices,0);
        assert!(db.get(&b).is_some());
    }

    #[test]
    fn clear_preserves_limits() {
        let mut db=BleDeviceDatabase::with_limits(limits(1));
        let t=Instant::now();
        db.ingest(&packet(1),t);
        db.ingest(&packet(2),t+Duration::from_secs(1));
        assert_eq!(db.evicted_devices,1);
        db.clear();
        assert!(db.is_empty());
        assert_eq!(db.limits().max_devices,1);
        assert_eq!(db.limits().device_ttl,Duration::from_secs(60));
        assert_eq!(db.evicted_devices,0);
        assert_eq!(db.expired_devices,0);
        assert_eq!(db.accepted_packets,0);
    }

    #[test]
    fn memory_stress() {
        let mut db=BleDeviceDatabase::with_limits(limits(256));
        let t=Instant::now();
        for i in 0..10000u32 {
            db.ingest(&packet(i),t+Duration::from_micros(i as u64));
            assert!(db.len()<=256);
        }
        assert_eq!(db.len(),256);
        assert_eq!(db.accepted_packets,10000);
        assert_eq!(db.evicted_devices,9744);
        assert_eq!(db.expired_devices,0);
        assert!(db.get(&packet(9999).transmitter().unwrap()).is_some());
        assert!(db.get(&packet(9744).transmitter().unwrap()).is_some());
        assert!(db.get(&packet(9743).transmitter().unwrap()).is_none());
    }

    #[test]
    fn time_saturation() {
        let mut db=BleDeviceDatabase::with_limits(limits(10));
        let t=Instant::now();
        let a=db.ingest(&packet(1),t+Duration::from_secs(10)).unwrap();
        let d=db.get(&a).unwrap();
        assert_eq!(d.age(t),Duration::ZERO);
        assert_eq!(d.idle_time(t),Duration::ZERO);
        assert!(d.is_active(t,db.limits().active_timeout));
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub enum BleDeviceSort {
    Address,Name,Company,DeviceType,RssiCurrent,RssiAverage,RssiEma,PacketCount,FirstSeen,
    #[default]
    LastSeen,
}

#[derive(Debug,Clone,Default)]
pub struct BleDeviceFilter {
    pub search: String,
    pub min_rssi: Option<i16>,
    pub max_rssi: Option<i16>,
    pub address_type: Option<crate::ble::BleAddressType>,
    pub channel: Option<u8>,
    pub pdu_type: Option<BlePduType>,
    pub active_only: bool,
    pub named_only: bool,
    pub known_only: bool,
    pub known: HashMap<BleAddress,String>,
    pub company_id: Option<u16>,
    pub service_uuid: Option<crate::ble::BleUuid>,
}

impl BleDeviceFilter {
    pub fn matches(&self,d:&BleDevice,now:Instant,active_timeout:std::time::Duration) -> bool {
        if self.active_only && !d.is_active(now,active_timeout) { return false; }
        let alias=self.known.get(&d.address);
        if self.known_only && alias.is_none() { return false; }
        if self.named_only && alias.is_none() && d.display_name().is_none() { return false; }
        if self.min_rssi.is_some_and(|v|d.rssi_current<v) { return false; }
        if self.max_rssi.is_some_and(|v|d.rssi_current>v) { return false; }
        if self.address_type.is_some_and(|v|d.address.address_type!=v) { return false; }
        if let Some(ch)=self.channel {
            if !(37..=39).contains(&ch) || d.channel_counts[(ch-37) as usize]==0 { return false; }
        }
        if self.pdu_type.is_some_and(|v|!d.pdu_counts.contains_key(&v)) { return false; }
        if self.company_id.is_some_and(|v|!d.metadata.manufacturers.contains_key(&v)) { return false; }
        if let Some(uuid)=self.service_uuid {
            let key=uuid.canonical();
            if !d.metadata.service_uuids.contains_key(&key) && !d.metadata.service_data.contains_key(&key) { return false; }
        }
        let q=self.search.trim().to_lowercase();
        if q.is_empty() { return true; }
        if alias.is_some_and(|n|n.to_lowercase().contains(&q)) || d.metadata.identify().kind.to_lowercase().contains(&q) { return true; }
        let mac=d.address.to_string().to_lowercase();
        if mac.contains(&q) { return true; }
        let compact=q.replace([':','-'],"");
        if !compact.is_empty() && mac.replace(":","").contains(&compact) { return true; }
        if d.display_name().is_some_and(|n|n.to_lowercase().contains(&q)) { return true; }
        if d.brand_hint().is_some_and(|n|n.to_lowercase().contains(&q))
            || crate::vendor::owner(d.address).is_some_and(|n|n.to_lowercase().contains(&q)) { return true; }
        for &id in d.metadata.manufacturers.keys() {
            if format!("{id:04x}").contains(&q) || format!("0x{id:04x}").contains(&q) { return true; }
            if crate::ble::company_name(id).is_some_and(|n|n.to_lowercase().contains(&q)) { return true; }
        }
        for uuid in d.metadata.service_uuids.values().copied().chain(d.metadata.solicitation_uuids.values().copied()).chain(d.metadata.service_data.values().map(|v|v.uuid)) {
            if uuid.to_string().to_lowercase().contains(&q) { return true; }
            if uuid.service_name().is_some_and(|n|n.to_lowercase().contains(&q)) { return true; }
        }
        false
    }
}

impl BleDeviceDatabase {
    pub fn query(&self,filter:&BleDeviceFilter,sort:BleDeviceSort,descending:bool,now:Instant) -> Vec<&BleDevice> {
        let mut rows:Vec<_>=self.devices.values().filter(|d|filter.matches(d,now,self.limits.active_timeout)).collect();
        // Resolve registry names only once per filtered device.
        let vendors: HashMap<_,_> = if sort == BleDeviceSort::Company {
            rows.iter().map(|d| {
                let (rank, label) = d.vendor_entry();
                (d.address, (rank, label.to_lowercase()))
            }).collect()
        } else { HashMap::new() };
        let types: HashMap<_,_> = if sort == BleDeviceSort::DeviceType {
            rows.iter().map(|d|(d.address,d.metadata.identify().kind)).collect()
        } else { HashMap::new() };
        let name = |d:&BleDevice| filter.known.get(&d.address).map(String::as_str).or_else(||d.display_name()).unwrap_or("").to_lowercase();
        rows.sort_by(|a,b| {
            let order=match sort {
                BleDeviceSort::DeviceType=>{
                    let (x,y)=(types[&a.address],types[&b.address]);
                    let missing=(x=="Unknown").cmp(&(y=="Unknown"));
                    if !missing.is_eq(){return missing;}
                    x.cmp(y)
                },
                BleDeviceSort::Company => {
                    let (ra, la) = &vendors[&a.address];
                    let (rb, lb) = &vendors[&b.address];
                    // Keep unidentified devices last in either direction.
                    if ra != rb { return ra.cmp(rb); }
                    la.cmp(lb)
                }
                BleDeviceSort::Address=>a.address.bytes.cmp(&b.address.bytes),
                BleDeviceSort::Name=>name(a).cmp(&name(b)),
                BleDeviceSort::RssiCurrent=>a.rssi_current.cmp(&b.rssi_current),
                BleDeviceSort::RssiAverage=>a.rssi_average().total_cmp(&b.rssi_average()),
                BleDeviceSort::RssiEma=>a.rssi_ema.total_cmp(&b.rssi_ema),
                BleDeviceSort::PacketCount=>a.packet_count.cmp(&b.packet_count),
                BleDeviceSort::FirstSeen=>a.first_seen.cmp(&b.first_seen),
                BleDeviceSort::LastSeen=>a.last_seen.cmp(&b.last_seen),
            };
            let order=if descending { order.reverse() } else { order };
            order.then_with(||a.address.bytes.cmp(&b.address.bytes)).then_with(||format!("{:?}",a.address.address_type).cmp(&format!("{:?}",b.address.address_type)))
        });
        rows
    }
}

#[cfg(test)]
mod query_tests {
    use super::*;
    use crate::ble::{BlePacket,BleAddressType,BleUuid,crc24_ble};
    use std::time::Duration;

    fn packet(id:u8,kind:u8,ch:u8,rssi:i16,ad:&[u8])->BleDecodedPacket {
        let mut data=vec![kind,(6+ad.len()) as u8,id,2,3,4,5,6];
        data.extend_from_slice(ad);
        let crc=crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        let p=BlePacket { frame_id:id as u32,queue_dropped:0,channel:ch,flags:1,rssi_dbm:rssi,receiver_metadata:0,data };
        BleDecodedPacket::decode(&p).unwrap()
    }

    fn fixture()->(BleDeviceDatabase,Instant) {
        let mut db=BleDeviceDatabase::new();
        let t=Instant::now();
        db.ingest(&packet(1,0,37,-80,&[6,9,65,108,112,104,97,4,255,76,0,1,3,3,15,24]),t);
        db.ingest(&packet(2,0x40,38,-40,&[5,9,66,101,116,97,4,255,6,0,2,3,3,10,24]),t+Duration::from_secs(10));
        db.ingest(&packet(3,2,39,-60,&[]),t+Duration::from_secs(20));
        db.ingest(&packet(1,4,38,-70,&[]),t+Duration::from_secs(25));
        (db,t+Duration::from_secs(35))
    }

    fn ids(rows:Vec<&BleDevice>)->Vec<u8> { rows.iter().map(|d|d.address.bytes[5]).collect() }

    #[test]
    fn mi_scale_company_and_brand_search() {
        let mut db = BleDeviceDatabase::new();
        let now = Instant::now();
        db.ingest(&packet(1,0,37,-60,b"\x09\x09MI_SCALE\x03\xff\x57\x01"),now);
        let mut f = BleDeviceFilter::default();
        for query in ["Xiaomi","Huami","0157"] {
            f.search = query.into();
            let rows = db.query(&f,BleDeviceSort::Address,false,now);
            assert_eq!(rows.len(),1);
            assert_eq!(rows[0].vendor_label(),"Xiaomi (name)");
        }
        f.search = "Huawei".into();
        assert!(db.query(&f,BleDeviceSort::Address,false,now).is_empty());
    }

    #[test]
    fn company_sort_keeps_ids_and_missing_last() {
        let (mut db,t) = fixture();
        db.ingest(&packet(4,0,37,-60,b"\x03\xff\xfe\xff"),t);
        db.ingest(&packet(5,0,37,-60,b"\x09\x09MI_SCALE"),t);
        let f = BleDeviceFilter::default();
        assert_eq!(ids(db.query(&f,BleDeviceSort::Company,false,t)), vec![1,2,5,4,3]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::Company,true,t)), vec![5,2,1,4,3]);
    }

    #[test]
    fn identify_sort_and_alias_filter() {
        let (mut db,t)=fixture();
        db.ingest(&packet(1,0,37,-60,&[3,0x19,0xc2,3]),t);
        db.ingest(&packet(2,0x40,37,-60,&[3,0x19,0x41,8]),t);
        let mut f=BleDeviceFilter::default();
        let rows=db.query(&f,BleDeviceSort::DeviceType,false,t);
        let key=rows[0].address;
        assert_eq!(ids(rows),vec![1,2,3]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::DeviceType,true,t)),vec![2,1,3]);
        f.known.insert(key,"My Pointer".into());
        f.search="pointer".into();
        assert_eq!(ids(db.query(&f,BleDeviceSort::Name,false,t)),vec![1]);
        f.search.clear();
        f.known_only=true;
        assert_eq!(ids(db.query(&f,BleDeviceSort::Name,false,t)),vec![1]);
    }

    #[test]
    fn address_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1,2,3]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,true,t)),vec![3,2,1]);
    }

    #[test]
    fn name_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        assert_eq!(ids(db.query(&f,BleDeviceSort::Name,false,t)),vec![3,1,2]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::Name,true,t)),vec![2,1,3]);
    }

    #[test]
    fn rssi_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        for sort in [BleDeviceSort::RssiCurrent,BleDeviceSort::RssiAverage,BleDeviceSort::RssiEma] {
            assert_eq!(ids(db.query(&f,sort,true,t)),vec![2,3,1]);
            assert_eq!(ids(db.query(&f,sort,false,t)),vec![1,3,2]);
        }
    }

    #[test]
    fn packet_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        assert_eq!(ids(db.query(&f,BleDeviceSort::PacketCount,true,t)),vec![1,2,3]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::PacketCount,false,t)),vec![2,3,1]);
    }

    #[test]
    fn time_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        assert_eq!(ids(db.query(&f,BleDeviceSort::FirstSeen,false,t)),vec![1,2,3]);
        assert_eq!(ids(db.query(&f,BleDeviceSort::LastSeen,true,t)),vec![1,3,2]);
    }

    #[test]
    fn stable_sort() {
        let (db,t)=fixture(); let f=BleDeviceFilter::default();
        for _ in 0..10 { assert_eq!(ids(db.query(&f,BleDeviceSort::PacketCount,true,t)),vec![1,2,3]); }
    }

    #[test]
    fn mac_search() {
        let (db,t)=fixture();
        for q in ["06:05:04:03:02:01","060504030201","06-05-04-03-02-01"] {
            let f=BleDeviceFilter { search:q.into(),..Default::default() };
            assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1]);
        }
    }

    #[test]
    fn name_search() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { search:" ALPHA ".into(),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1]);
    }

    #[test]
    fn company_search() {
        let (db,t)=fixture();
        for q in ["apple","004C","0x004c"] {
            let f=BleDeviceFilter { search:q.into(),..Default::default() };
            assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1]);
        }
        let f=BleDeviceFilter { company_id:Some(6),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![2]);
    }

    #[test]
    fn uuid_search() {
        let (db,t)=fixture();
        for q in ["180F","battery service"] {
            let f=BleDeviceFilter { search:q.into(),..Default::default() };
            assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1]);
        }
        let f=BleDeviceFilter { service_uuid:Some(BleUuid::U128(BleUuid::U16(0x180A).canonical())),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![2]);
    }

    #[test]
    fn rssi_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { min_rssi:Some(-65),max_rssi:Some(-45),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![3]);
    }

    #[test]
    fn address_type_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { address_type:Some(BleAddressType::NonResolvablePrivate),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![2]);
    }

    #[test]
    fn channel_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { channel:Some(38),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1,2]);
        let f=BleDeviceFilter { channel:Some(40),..Default::default() };
        assert!(db.query(&f,BleDeviceSort::Address,false,t).is_empty());
    }

    #[test]
    fn pdu_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { pdu_type:Some(BlePduType::ScanRsp),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1]);
    }

    #[test]
    fn active_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { active_only:true,..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t+Duration::from_secs(10))),vec![1,3]);
    }

    #[test]
    fn named_filter() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { named_only:true,..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![1,2]);
    }

    #[test]
    fn combined_filters() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { named_only:true,channel:Some(38),min_rssi:Some(-50),company_id:Some(6),..Default::default() };
        assert_eq!(ids(db.query(&f,BleDeviceSort::Address,false,t)),vec![2]);
    }

    #[test]
    fn empty_results() {
        let (db,t)=fixture();
        let f=BleDeviceFilter { search:"nonexistent-device".into(),..Default::default() };
        assert!(db.query(&f,BleDeviceSort::Address,false,t).is_empty());
        assert!(BleDeviceDatabase::new().query(&BleDeviceFilter::default(),BleDeviceSort::default(),true,t).is_empty());
    }
}
