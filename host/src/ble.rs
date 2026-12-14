use crate::protocol::{Frame, ble};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlePacket {
    pub frame_id: u32,
    pub queue_dropped: u32,
    pub channel: u8,
    pub flags: u8,
    pub rssi_dbm: i16,
    pub receiver_metadata: u8,
    pub data: Vec<u8>,
}

impl BlePacket {
    pub fn decode(f: &Frame) -> Result<Self, &'static str> {
        let p = &f.payload;
        if f.kind != ble::PACKET || p.len() < ble::PACKET_HEADER_LEN {
            return Err("Invalid BLE packet frame");
        }
        let n = p[13] as usize;
        if !(ble::PACKET_MIN_DATA..=ble::PACKET_MAX_DATA).contains(&n)
            || p.len() != ble::PACKET_HEADER_LEN + n {
            return Err("Invalid BLE packet length");
        }
        if !ble::CHANNELS.contains(&p[8]) {
            return Err("Invalid BLE channel");
        }
        let frame_id = u32::from_le_bytes(p[0..4].try_into().unwrap());
        if f.seq != frame_id as u16 {
            return Err("Invalid BLE frame sequence");
        }
        let data = &p[ble::PACKET_HEADER_LEN..];
        if (data[1] & 0x3f) as usize + 5 != n {
            return Err("Invalid BLE PDU length");
        }
        Ok(Self {
            frame_id,
            queue_dropped: u32::from_le_bytes(p[4..8].try_into().unwrap()),
            channel: p[8],
            flags: p[9],
            rssi_dbm: i16::from_le_bytes(p[10..12].try_into().unwrap()),
            receiver_metadata: p[12],
            data: data.to_vec(),
        })
    }

    pub fn frequency_mhz(&self) -> u16 {
        match self.channel {
            37 => 2402,
            38 => 2426,
            39 => 2480,
            _ => 0,
        }
    }

    pub fn pdu_type(&self) -> u8 {
        self.data[0] & 0x0f
    }

    pub fn pdu_payload(&self) -> &[u8] {
        &self.data[2..self.data.len()-3]
    }

    pub fn crc24_bytes(&self) -> [u8; 3] {
        self.data[self.data.len()-3..].try_into().unwrap()
    }
}

fn read_u32(p: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(p[offset..offset+4].try_into().unwrap())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleStatus {
    pub stage: u8,
    pub error: u8,
    pub active_channel: u8,
    pub streaming: bool,
    pub packets_ok: u32,
    pub packets_crc_bad: u32,
    pub packets_error: u32,
    pub restarts: u32,
    pub channel_switches: u32,
    pub queue_dropped: u32,
    pub frames_encoded: u32,
    pub frames_submitted: u32,
    pub invalid_packets: u32,
    pub queue_count: u8,
    pub queue_high_water: u8,
    pub session_active: bool,
    pub queue_capacity: u8,
}

impl BleStatus {
    pub fn decode(f: &Frame) -> Result<Self, &'static str> {
        let p = &f.payload;
        if f.kind != ble::STATUS || p.len() != ble::STATUS_LEN {
            return Err("Invalid BLE status frame");
        }
        Ok(Self {
            stage: p[0],
            error: p[1],
            active_channel: p[2],
            streaming: p[3] != 0,
            packets_ok: read_u32(p, 4),
            packets_crc_bad: read_u32(p, 8),
            packets_error: read_u32(p, 12),
            restarts: read_u32(p, 16),
            channel_switches: read_u32(p, 20),
            queue_dropped: read_u32(p, 24),
            frames_encoded: read_u32(p, 28),
            frames_submitted: read_u32(p, 32),
            invalid_packets: read_u32(p, 36),
            queue_count: p[40],
            queue_high_water: p[41],
            session_active: p[42] != 0,
            queue_capacity: p[43],
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleIsrStatus {
    pub rf_events: u32,
    pub dma_completed: u32,
    pub buffer_dropped: u32,
    pub rf_errors: u32,
    pub dma_timeouts: u32,
    pub flag_both: u32,
    pub sw_crc_ok: u32,
    pub sw_crc_bad: u32,
}

impl BleIsrStatus {
    pub fn decode(f: &Frame) -> Result<Self, &'static str> {
        let p = &f.payload;
        if f.kind != ble::ISR_STATUS || p.len() != ble::ISR_STATUS_LEN {
            return Err("Invalid BLE ISR status frame");
        }
        Ok(Self {
            rf_events: read_u32(p, 0),
            dma_completed: read_u32(p, 4),
            buffer_dropped: read_u32(p, 8),
            rf_errors: read_u32(p, 12),
            dma_timeouts: read_u32(p, 16),
            flag_both: read_u32(p, 20),
            sw_crc_ok: read_u32(p, 24),
            sw_crc_bad: read_u32(p, 28),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleChannelStatus {
    pub packets_ok: [u32; 3],
    pub packets_crc_bad: [u32; 3],
    pub packets_error: [u32; 3],
    pub visits: [u32; 3],
    pub switches: u32,
    pub switch_busy: u32,
    pub switch_errors: u32,
}

impl BleChannelStatus {
    pub fn decode(f: &Frame) -> Result<Self, &'static str> {
        let p = &f.payload;
        if f.kind != ble::CHANNEL_STATUS || p.len() != ble::CHANNEL_STATUS_LEN {
            return Err("Invalid BLE channel status frame");
        }
        Ok(Self {
            packets_ok: std::array::from_fn(|i| read_u32(p, i*4)),
            packets_crc_bad: std::array::from_fn(|i| read_u32(p, 12+i*4)),
            packets_error: std::array::from_fn(|i| read_u32(p, 24+i*4)),
            visits: std::array::from_fn(|i| read_u32(p, 36+i*4)),
            switches: read_u32(p, 48),
            switch_busy: read_u32(p, 52),
            switch_errors: read_u32(p, 56),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> Frame {
        let mut p = Vec::new();
        p.extend_from_slice(&123u32.to_le_bytes());
        p.extend_from_slice(&7u32.to_le_bytes());
        p.extend_from_slice(&[37, 1]);
        p.extend_from_slice(&(-65i16).to_le_bytes());
        p.extend_from_slice(&[0x42, 11]);
        p.extend_from_slice(&[0x00, 0x06, 1, 2, 3, 4, 5, 6, 0xaa, 0xbb, 0xcc]);
        Frame { kind: ble::PACKET, seq: 123, payload: p }
    }

    fn status(kind: u8, len: usize) -> Frame {
        Frame { kind, seq: 1, payload: vec![0; len] }
    }

    fn put32(p: &mut [u8], offset: usize, value: u32) {
        p[offset..offset+4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn packet_decode() {
        let p = BlePacket::decode(&packet()).unwrap();
        assert_eq!(p.frame_id, 123);
        assert_eq!(p.queue_dropped, 7);
        assert_eq!(p.channel, 37);
        assert_eq!(p.flags, 1);
        assert_eq!(p.rssi_dbm, -65);
        assert_eq!(p.receiver_metadata, 0x42);
        assert_eq!(p.pdu_type(), 0);
        assert_eq!(p.pdu_payload(), &[1, 2, 3, 4, 5, 6]);
        assert_eq!(p.crc24_bytes(), [0xaa, 0xbb, 0xcc]);
    }

    #[test]
    fn packet_frequencies() {
        for (channel, mhz) in [(37,2402),(38,2426),(39,2480)] {
            let mut f = packet();
            f.payload[8] = channel;
            assert_eq!(BlePacket::decode(&f).unwrap().frequency_mhz(), mhz);
        }
    }

    #[test]
    fn packet_bad_kind() {
        let mut f = packet(); f.kind = 0x90;
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn packet_short_header() {
        let mut f = packet(); f.payload.truncate(13);
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn packet_bad_length() {
        let mut f = packet(); f.payload.pop();
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn packet_bad_channel() {
        let mut f = packet(); f.payload[8] = 36;
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn packet_bad_sequence() {
        let mut f = packet(); f.seq = 124;
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn packet_bad_pdu_length() {
        let mut f = packet(); f.payload[15] = 7;
        assert!(BlePacket::decode(&f).is_err());
    }

    #[test]
    fn status_decode() {
        let mut f = status(ble::STATUS, 44);
        f.payload[0..4].copy_from_slice(&[4,0,38,1]);
        for i in 0..9 { put32(&mut f.payload, 4+i*4, 100+i as u32); }
        f.payload[40..44].copy_from_slice(&[2,5,1,32]);
        let s = BleStatus::decode(&f).unwrap();
        assert_eq!((s.stage,s.error,s.active_channel,s.streaming),(4,0,38,true));
        assert_eq!([s.packets_ok,s.packets_crc_bad,s.packets_error,s.restarts,s.channel_switches,s.queue_dropped,s.frames_encoded,s.frames_submitted,s.invalid_packets],[100,101,102,103,104,105,106,107,108]);
        assert_eq!((s.queue_count,s.queue_high_water,s.session_active,s.queue_capacity),(2,5,true,32));
    }

    #[test]
    fn status_invalid() {
        assert!(BleStatus::decode(&status(ble::STATUS,43)).is_err());
        assert!(BleStatus::decode(&status(ble::PACKET,44)).is_err());
    }

    #[test]
    fn isr_decode() {
        let mut f = status(ble::ISR_STATUS,32);
        for i in 0..8 { put32(&mut f.payload,i*4,200+i as u32); }
        let s = BleIsrStatus::decode(&f).unwrap();
        assert_eq!([s.rf_events,s.dma_completed,s.buffer_dropped,s.rf_errors,s.dma_timeouts,s.flag_both,s.sw_crc_ok,s.sw_crc_bad],[200,201,202,203,204,205,206,207]);
    }

    #[test]
    fn isr_invalid() {
        assert!(BleIsrStatus::decode(&status(ble::ISR_STATUS,31)).is_err());
        assert!(BleIsrStatus::decode(&status(ble::STATUS,32)).is_err());
    }

    #[test]
    fn channel_decode() {
        let mut f = status(ble::CHANNEL_STATUS,60);
        for i in 0..15 { put32(&mut f.payload,i*4,300+i as u32); }
        let s = BleChannelStatus::decode(&f).unwrap();
        assert_eq!(s.packets_ok,[300,301,302]);
        assert_eq!(s.packets_crc_bad,[303,304,305]);
        assert_eq!(s.packets_error,[306,307,308]);
        assert_eq!(s.visits,[309,310,311]);
        assert_eq!((s.switches,s.switch_busy,s.switch_errors),(312,313,314));
    }

    #[test]
    fn channel_bad_length() {
        assert!(BleChannelStatus::decode(&status(ble::CHANNEL_STATUS,59)).is_err());
    }

    #[test]
    fn channel_bad_kind() {
        assert!(BleChannelStatus::decode(&status(ble::STATUS,60)).is_err());
    }
}

const fn crc24_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xDA6000 } else { crc >> 1 };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC24_TABLE: [u32; 256] = crc24_table();

pub fn crc24_ble(data: &[u8]) -> u32 {
    let mut crc = 0xAAAAAAu32;
    for &byte in data {
        let index = ((crc ^ byte as u32) & 0xff) as usize;
        crc = (crc >> 8) ^ CRC24_TABLE[index];
    }
    crc & 0xFFFFFF
}

impl BlePacket {
    pub fn crc24_received(&self) -> u32 {
        let b = self.crc24_bytes();
        u32::from_le_bytes([b[0], b[1], b[2], 0])
    }

    pub fn crc24_calculated(&self) -> u32 {
        crc24_ble(&self.data[..self.data.len()-3])
    }

    pub fn crc24_valid(&self) -> bool {
        self.data.len() >= 5 && self.crc24_received() == self.crc24_calculated()
    }
}

#[cfg(test)]
mod crc24_tests {
    use super::*;

    const REAL_PACKET: [u8; 38] = [0x20,0x21,0xCB,0x76,0x58,0x56,0xC2,0xED,0x02,0x01,0x05,0x03,0x03,0x00,0xFF,0x08,0x1B,0xCB,0x76,0x58,0x56,0xC2,0xED,0x66,0x0A,0xFF,0x42,0x4C,0x42,0x4C,0x55,0x45,0x54,0x54,0x49,0x2D,0x06,0x0C];

    fn real_packet() -> BlePacket {
        BlePacket { frame_id: 1, queue_dropped: 0, channel: 37, flags: 1, rssi_dbm: -60, receiver_metadata: 34, data: REAL_PACKET.to_vec() }
    }

    #[test]
    fn crc24_empty() {
        assert_eq!(crc24_ble(&[]), 0xAAAAAA);
    }

    #[test]
    fn crc24_reference() {
        assert_eq!(crc24_ble(b"123456789"), 0xC25A56);
    }

    #[test]
    fn crc24_real_packet() {
        let p = real_packet();
        assert_eq!(p.crc24_received(), 0x0C062D);
        assert_eq!(p.crc24_calculated(), 0x0C062D);
        assert!(p.crc24_valid());
    }

    #[test]
    fn crc24_corrupted_packet() {
        let mut p = real_packet();
        for i in 0..p.data.len() {
            for bit in 0..8 {
                p.data[i] ^= 1 << bit;
                assert!(!p.crc24_valid());
                p.data[i] ^= 1 << bit;
            }
        }
        assert!(p.crc24_valid());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlePduType {
    AdvInd,
    AdvDirectInd,
    AdvNonconnInd,
    ScanReq,
    ScanRsp,
    ConnectInd,
    AdvScanInd,
    AdvExtInd,
    Unknown(u8),
}

impl BlePduType {
    pub fn from_raw(raw: u8) -> Self {
        match raw & 0x0f {
            0 => Self::AdvInd,
            1 => Self::AdvDirectInd,
            2 => Self::AdvNonconnInd,
            3 => Self::ScanReq,
            4 => Self::ScanRsp,
            5 => Self::ConnectInd,
            6 => Self::AdvScanInd,
            7 => Self::AdvExtInd,
            n => Self::Unknown(n),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::AdvInd => "ADV_IND",
            Self::AdvDirectInd => "ADV_DIRECT_IND",
            Self::AdvNonconnInd => "ADV_NONCONN_IND",
            Self::ScanReq => "SCAN_REQ",
            Self::ScanRsp => "SCAN_RSP",
            Self::ConnectInd => "CONNECT_IND",
            Self::AdvScanInd => "ADV_SCAN_IND",
            Self::AdvExtInd => "ADV_EXT_IND",
            Self::Unknown(_) => "UNKNOWN",
        }
    }

    pub fn has_legacy_ad_data(self) -> bool {
        matches!(self, Self::AdvInd | Self::AdvNonconnInd | Self::ScanRsp | Self::AdvScanInd)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlePduHeader {
    pub pdu_type: BlePduType,
    pub tx_add: bool,
    pub rx_add: bool,
    pub ch_sel: bool,
    pub rfu: bool,
    pub payload_length: u8,
    pub length_rfu: u8,
}

impl BlePduHeader {
    pub fn decode(data: &[u8]) -> Result<Self, &'static str> {
        if data.len() < 2 { return Err("Truncated BLE PDU header"); }
        Ok(Self {
            pdu_type: BlePduType::from_raw(data[0]),
            tx_add: data[0] & 0x40 != 0,
            rx_add: data[0] & 0x80 != 0,
            ch_sel: data[0] & 0x20 != 0,
            rfu: data[0] & 0x10 != 0,
            payload_length: data[1] & 0x3f,
            length_rfu: data[1] >> 6,
        })
    }
}

impl BlePacket {
    pub fn header(&self) -> Result<BlePduHeader, &'static str> {
        BlePduHeader::decode(&self.data)
    }
}

#[cfg(test)]
mod pdu_header_tests {
    use super::*;
    #[test]
    fn pdu_types() {
        let names = ["ADV_IND","ADV_DIRECT_IND","ADV_NONCONN_IND","SCAN_REQ","SCAN_RSP","CONNECT_IND","ADV_SCAN_IND","ADV_EXT_IND"];
        for (i,name) in names.iter().enumerate() { assert_eq!(BlePduType::from_raw(i as u8).name(),*name); }
    }
    #[test]
    fn pdu_unknown() {
        for i in 8..16 { assert_eq!(BlePduType::from_raw(i),BlePduType::Unknown(i)); }
    }
    #[test]
    fn pdu_header_flags() {
        let h = BlePduHeader::decode(&[0xe0,0x21]).unwrap();
        assert_eq!(h.pdu_type,BlePduType::AdvInd);
        assert!(h.tx_add && h.rx_add && h.ch_sel);
        assert!(!h.rfu);
        assert_eq!(h.payload_length,33);
    }
    #[test]
    fn pdu_header_reserved_bits() {
        let h = BlePduHeader::decode(&[0x10,0xc6]).unwrap();
        assert!(h.rfu);
        assert_eq!(h.length_rfu,3);
        assert_eq!(h.payload_length,6);
    }
    #[test]
    fn pdu_header_short() {
        assert!(BlePduHeader::decode(&[]).is_err());
        assert!(BlePduHeader::decode(&[0]).is_err());
    }
    #[test]
    fn pdu_ad_data_types() {
        for i in 0..16 { assert_eq!(BlePduType::from_raw(i).has_legacy_ad_data(),matches!(i,0|2|4|6)); }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BleAddressType {
    Public,
    RandomStatic,
    ResolvablePrivate,
    NonResolvablePrivate,
    ReservedRandom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct BleAddress {
    pub bytes: [u8; 6],
    pub address_type: BleAddressType,
}

impl BleAddress {
    pub fn decode(data: &[u8], random: bool) -> Result<Self, &'static str> {
        if data.len() < 6 { return Err("Truncated BLE address"); }
        let mut bytes: [u8; 6] = data[..6].try_into().unwrap();
        bytes.reverse();
        let address_type = if !random {
            BleAddressType::Public
        } else {
            match bytes[0] >> 6 {
                0 => BleAddressType::NonResolvablePrivate,
                1 => BleAddressType::ResolvablePrivate,
                2 => BleAddressType::ReservedRandom,
                _ => BleAddressType::RandomStatic,
            }
        };
        Ok(Self { bytes, address_type })
    }
}

impl std::fmt::Display for BleAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let b = self.bytes;
        write!(f,"{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",b[0],b[1],b[2],b[3],b[4],b[5])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BleAddresses {
    pub advertiser: Option<BleAddress>,
    pub scanner: Option<BleAddress>,
    pub initiator: Option<BleAddress>,
    pub target: Option<BleAddress>,
}

impl BleAddresses {
    pub fn decode(header: BlePduHeader, payload: &[u8]) -> Result<Self, &'static str> {
        let mut a = Self::default();
        match header.pdu_type {
            BlePduType::AdvInd | BlePduType::AdvNonconnInd | BlePduType::ScanRsp | BlePduType::AdvScanInd => {
                if !(6..=37).contains(&payload.len()) { return Err("Invalid legacy advertising length"); }
                a.advertiser = Some(BleAddress::decode(payload,header.tx_add)?);
            }
            BlePduType::AdvDirectInd => {
                if payload.len() != 12 { return Err("Invalid ADV_DIRECT_IND length"); }
                a.advertiser = Some(BleAddress::decode(payload,header.tx_add)?);
                a.target = Some(BleAddress::decode(&payload[6..],header.rx_add)?);
            }
            BlePduType::ScanReq => {
                if payload.len() != 12 { return Err("Invalid SCAN_REQ length"); }
                a.scanner = Some(BleAddress::decode(payload,header.tx_add)?);
                a.advertiser = Some(BleAddress::decode(&payload[6..],header.rx_add)?);
            }
            BlePduType::ConnectInd => {
                if payload.len() != 34 { return Err("Invalid CONNECT_IND length"); }
                a.initiator = Some(BleAddress::decode(payload,header.tx_add)?);
                a.advertiser = Some(BleAddress::decode(&payload[6..],header.rx_add)?);
            }
            _ => {}
        }
        Ok(a)
    }
}

impl BlePacket {
    pub fn addresses(&self) -> Result<BleAddresses, &'static str> {
        if self.data.len() < 5 { return Err("Truncated BLE packet"); }
        BleAddresses::decode(self.header()?,self.pdu_payload())
    }
}

#[cfg(test)]
mod address_tests {
    use super::*;

    #[test]
    fn address_byte_order() {
        let a = BleAddress::decode(&[0xCB,0x76,0x58,0x56,0xC2,0xED],false).unwrap();
        assert_eq!(a.to_string(),"ED:C2:56:58:76:CB");
        assert_eq!(a.address_type,BleAddressType::Public);
    }

    #[test]
    fn address_random_types() {
        for (msb,kind) in [(0x01,BleAddressType::NonResolvablePrivate),(0x41,BleAddressType::ResolvablePrivate),(0x81,BleAddressType::ReservedRandom),(0xC1,BleAddressType::RandomStatic)] {
            let a = BleAddress::decode(&[1,2,3,4,5,msb],true).unwrap();
            assert_eq!(a.address_type,kind);
        }
    }

    #[test]
    fn address_truncated() {
        assert!(BleAddress::decode(&[1,2,3,4,5],false).is_err());
    }

    #[test]
    fn advertising_addresses() {
        for kind in [0u8,2,4,6] {
            let h = BlePduHeader::decode(&[kind|0x40,6]).unwrap();
            let a = BleAddresses::decode(h,&[1,2,3,4,5,0xC6]).unwrap();
            assert_eq!(a.advertiser.unwrap().address_type,BleAddressType::RandomStatic);
            assert!(a.scanner.is_none() && a.initiator.is_none() && a.target.is_none());
        }
    }

    #[test]
    fn directed_advertising() {
        let h = BlePduHeader::decode(&[0x81,12]).unwrap();
        let a = BleAddresses::decode(h,&[1,2,3,4,5,6,7,8,9,10,11,0x4C]).unwrap();
        assert_eq!(a.advertiser.unwrap().address_type,BleAddressType::Public);
        assert_eq!(a.target.unwrap().address_type,BleAddressType::ResolvablePrivate);
    }

    #[test]
    fn scan_request_roles() {
        let h = BlePduHeader::decode(&[0x43,12]).unwrap();
        let a = BleAddresses::decode(h,&[1,2,3,4,5,0xC6,7,8,9,10,11,12]).unwrap();
        assert_eq!(a.scanner.unwrap().to_string(),"C6:05:04:03:02:01");
        assert_eq!(a.advertiser.unwrap().to_string(),"0C:0B:0A:09:08:07");
        assert_eq!(a.advertiser.unwrap().address_type,BleAddressType::Public);
    }

    #[test]
    fn connect_request_roles() {
        let h = BlePduHeader::decode(&[0x85,34]).unwrap();
        let mut p = [0u8;34];
        p[..12].copy_from_slice(&[1,2,3,4,5,6,7,8,9,10,11,0xCC]);
        let a = BleAddresses::decode(h,&p).unwrap();
        assert_eq!(a.initiator.unwrap().address_type,BleAddressType::Public);
        assert_eq!(a.advertiser.unwrap().address_type,BleAddressType::RandomStatic);
    }

    #[test]
    fn invalid_address_payloads() {
        for (kind,len) in [(0u8,5usize),(2,38),(1,11),(3,13),(5,33)] {
            let h = BlePduHeader::decode(&[kind,len as u8]).unwrap();
            assert!(BleAddresses::decode(h,&vec![0;len]).is_err());
        }
    }

    #[test]
    fn unsupported_pdu_addresses() {
        for kind in 7..16 {
            let h = BlePduHeader::decode(&[kind,0]).unwrap();
            assert_eq!(BleAddresses::decode(h,&[]).unwrap(),BleAddresses::default());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleAdStructure {
    pub offset: usize,
    pub ad_type: u8,
    pub data: Vec<u8>,
}

impl BleAdStructure {
    pub fn type_name(&self) -> &'static str {
        match self.ad_type {
            0x01 => "Flags",
            0x02 => "Incomplete 16-bit Service UUIDs",
            0x03 => "Complete 16-bit Service UUIDs",
            0x04 => "Incomplete 32-bit Service UUIDs",
            0x05 => "Complete 32-bit Service UUIDs",
            0x06 => "Incomplete 128-bit Service UUIDs",
            0x07 => "Complete 128-bit Service UUIDs",
            0x08 => "Shortened Local Name",
            0x09 => "Complete Local Name",
            0x0A => "TX Power Level",
            0x12 => "Peripheral Connection Interval Range",
            0x14 => "16-bit Service Solicitation UUIDs",
            0x15 => "128-bit Service Solicitation UUIDs",
            0x16 => "16-bit Service Data",
            0x19 => "Appearance",
            0x1A => "Advertising Interval",
            0x1B => "LE Bluetooth Device Address",
            0x1C => "LE Role",
            0x1F => "32-bit Service Solicitation UUIDs",
            0x20 => "32-bit Service Data",
            0x21 => "128-bit Service Data",
            0x24 => "URI",
            0xFF => "Manufacturer Specific Data",
            _ => "Unknown AD Type",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BleAdData {
    pub structures: Vec<BleAdStructure>,
    pub terminated: bool,
    pub trailing_bytes: Vec<u8>,
    pub malformed_offset: Option<usize>,
}

impl BleAdData {
    pub fn parse(data: &[u8]) -> Self {
        let mut result = Self::default();
        let mut offset = 0usize;
        while offset < data.len() {
            let len = data[offset] as usize;
            if len == 0 {
                result.terminated = true;
                result.trailing_bytes = data[offset+1..].to_vec();
                break;
            }
            if len > data.len()-offset-1 {
                result.malformed_offset = Some(offset);
                result.trailing_bytes = data[offset..].to_vec();
                break;
            }
            let end = offset+1+len;
            result.structures.push(BleAdStructure {
                offset,
                ad_type: data[offset+1],
                data: data[offset+2..end].to_vec(),
            });
            offset = end;
        }
        result
    }

    pub fn is_well_formed(&self) -> bool {
        self.malformed_offset.is_none() && self.trailing_bytes.iter().all(|&b| b == 0)
    }

    pub fn find(&self, ad_type: u8) -> Option<&BleAdStructure> {
        self.structures.iter().find(|s| s.ad_type == ad_type)
    }
}

impl BlePacket {
    pub fn advertising_data(&self) -> Result<Option<BleAdData>, &'static str> {
        if self.data.len() < 5 { return Err("Truncated BLE packet"); }
        let header = self.header()?;
        if !header.pdu_type.has_legacy_ad_data() { return Ok(None); }
        let payload = self.pdu_payload();
        if !(6..=37).contains(&payload.len()) || payload.len() != header.payload_length as usize {
            return Err("Invalid advertising payload length");
        }
        Ok(Some(BleAdData::parse(&payload[6..])))
    }
}

#[cfg(test)]
mod ad_structure_tests {
    use super::*;

    #[test]
    fn ad_multiple_structures() {
        let a = BleAdData::parse(&[2,1,6,5,9,84,69,83,84]);
        assert!(a.is_well_formed());
        assert_eq!(a.structures.len(),2);
        assert_eq!(a.structures[0].offset,0);
        assert_eq!(a.structures[1].offset,3);
        assert_eq!(a.find(1).unwrap().data,vec![6]);
        assert_eq!(a.find(9).unwrap().data,b"TEST");
    }

    #[test]
    fn ad_empty() {
        let a = BleAdData::parse(&[]);
        assert!(a.is_well_formed());
        assert!(a.structures.is_empty());
    }

    #[test]
    fn ad_zero_terminator() {
        let a = BleAdData::parse(&[2,1,6,0,0,0]);
        assert!(a.terminated && a.is_well_formed());
        assert_eq!(a.trailing_bytes,vec![0,0]);
    }

    #[test]
    fn ad_nonzero_trailing() {
        let a = BleAdData::parse(&[0,1,2]);
        assert!(a.terminated);
        assert!(!a.is_well_formed());
    }

    #[test]
    fn ad_truncated() {
        let a = BleAdData::parse(&[2,1,6,5,9,65]);
        assert_eq!(a.structures.len(),1);
        assert_eq!(a.malformed_offset,Some(3));
        assert_eq!(a.trailing_bytes,vec![5,9,65]);
        assert!(!a.is_well_formed());
    }

    #[test]
    fn ad_unknown_type() {
        let a = BleAdData::parse(&[3,0xFE,1,2]);
        assert!(a.is_well_formed());
        assert_eq!(a.structures[0].type_name(),"Unknown AD Type");
        assert_eq!(a.structures[0].data,vec![1,2]);
    }

    #[test]
    fn ad_type_without_data() {
        let a = BleAdData::parse(&[1,0xFE]);
        assert!(a.is_well_formed());
        assert!(a.structures[0].data.is_empty());
    }

    #[test]
    fn ad_duplicate_types() {
        let a = BleAdData::parse(&[2,0xFF,1,2,0xFF,2]);
        assert_eq!(a.structures.len(),2);
        assert_eq!(a.structures[1].data,vec![2]);
    }

    #[test]
    fn ad_from_packet() {
        let p = BlePacket { frame_id:1,queue_dropped:0,channel:37,flags:1,rssi_dbm:-60,receiver_metadata:34,data:vec![0,9,1,2,3,4,5,6,2,1,6,0,0,0] };
        let a = p.advertising_data().unwrap().unwrap();
        assert_eq!(a.find(1).unwrap().data,vec![6]);
    }

    #[test]
    fn ad_scan_request_ignored() {
        let p = BlePacket { frame_id:1,queue_dropped:0,channel:38,flags:1,rssi_dbm:-60,receiver_metadata:34,data:vec![3,12,1,2,3,4,5,6,7,8,9,10,11,12,0,0,0] };
        assert!(p.advertising_data().unwrap().is_none());
    }

    #[test]
    fn ad_invalid_packet_length() {
        let p = BlePacket { frame_id:1,queue_dropped:0,channel:39,flags:1,rssi_dbm:-60,receiver_metadata:34,data:vec![0,6,1,2,3,4,5,0,0,0] };
        assert!(p.advertising_data().is_err());
    }
}

pub fn company_name(id: u16) -> Option<&'static str> {
    crate::vendor::company(id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleManufacturerData {
    pub company_id: u16,
    pub data: Vec<u8>,
}

impl BleManufacturerData {
    pub fn decode(ad: &BleAdStructure) -> Result<Self, &'static str> {
        if ad.ad_type != 0xFF { return Err("Not manufacturer specific data"); }
        if ad.data.len() < 2 { return Err("Truncated company identifier"); }
        Ok(Self {
            company_id: u16::from_le_bytes([ad.data[0],ad.data[1]]),
            data: ad.data[2..].to_vec(),
        })
    }

    pub fn company_name(&self) -> Option<&'static str> {
        company_name(self.company_id)
    }
}

impl BleAdData {
    pub fn manufacturer_data(&self) -> impl Iterator<Item = Result<BleManufacturerData, &'static str>> + '_ {
        self.structures.iter().filter(|ad| ad.ad_type == 0xFF).map(BleManufacturerData::decode)
    }
}

#[cfg(test)]
mod manufacturer_tests {
    use super::*;

    #[test]
    fn manufacturer_apple() {
        let a = BleAdData::parse(&[6,0xFF,0x4C,0x00,0x02,0x15,0xAA]);
        let m = a.manufacturer_data().next().unwrap().unwrap();
        assert_eq!(m.company_id,0x004C);
        assert_eq!(m.company_name(),Some("Apple"));
        assert_eq!(m.data,vec![0x02,0x15,0xAA]);
    }

    #[test]
    fn manufacturer_little_endian() {
        let a = BleAdData::parse(&[4,0xFF,0xE5,0x02,0xAB]);
        let m = a.manufacturer_data().next().unwrap().unwrap();
        assert_eq!(m.company_id,0x02E5);
        assert_eq!(m.company_name(),Some("Espressif Systems"));
        assert_eq!(m.data,vec![0xAB]);
    }

    #[test]
    fn manufacturer_unknown() {
        let a = BleAdData::parse(&[5,0xFF,0xFE,0xFF,0xAA,0xBB]);
        let m = a.manufacturer_data().next().unwrap().unwrap();
        assert_eq!(m.company_id,0xFFFE);
        assert_eq!(m.company_name(),None);
        assert_eq!(m.data,vec![0xAA,0xBB]);
    }

    #[test]
    fn manufacturer_empty_payload() {
        let a = BleAdData::parse(&[3,0xFF,0x75,0x00]);
        let m = a.manufacturer_data().next().unwrap().unwrap();
        assert_eq!(m.company_name(),Some("Samsung Electronics"));
        assert!(m.data.is_empty());
    }

    #[test]
    fn manufacturer_truncated() {
        for raw in [&[1,0xFF][..],&[2,0xFF,0x4C][..]] {
            let a = BleAdData::parse(raw);
            assert!(a.manufacturer_data().next().unwrap().is_err());
        }
    }

    #[test]
    fn manufacturer_wrong_type() {
        let a = BleAdStructure { offset:0,ad_type:0x09,data:vec![0x4C,0] };
        assert!(BleManufacturerData::decode(&a).is_err());
    }

    #[test]
    fn manufacturer_multiple() {
        let a = BleAdData::parse(&[2,1,6,4,0xFF,0x4C,0,0xAA,4,0xFF,0x75,0,0xBB]);
        let m: Vec<_> = a.manufacturer_data().map(Result::unwrap).collect();
        assert_eq!(m.len(),2);
        assert_eq!(m[0].company_id,0x004C);
        assert_eq!(m[1].company_id,0x0075);
    }

    #[test]
    fn manufacturer_absent() {
        let a = BleAdData::parse(&[2,1,6]);
        assert_eq!(a.manufacturer_data().count(),0);
    }

    #[test]
    fn manufacturer_malformed_then_valid() {
        let a = BleAdData::parse(&[2,0xFF,0x4C,3,0xFF,0x59,0]);
        let mut m = a.manufacturer_data();
        assert!(m.next().unwrap().is_err());
        assert_eq!(m.next().unwrap().unwrap().company_id,0x0059);
        assert!(m.next().is_none());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BleUuid {
    U16(u16),
    U32(u32),
    U128([u8;16]),
}

impl BleUuid {
    pub fn decode(data: &[u8]) -> Result<Self, &'static str> {
        match data.len() {
            2 => Ok(Self::U16(u16::from_le_bytes(data.try_into().unwrap()))),
            4 => Ok(Self::U32(u32::from_le_bytes(data.try_into().unwrap()))),
            16 => {
                let mut b: [u8;16] = data.try_into().unwrap();
                b.reverse();
                Ok(Self::U128(b))
            }
            _ => Err("Invalid UUID length"),
        }
    }

    pub fn canonical(self) -> [u8;16] {
        let mut b = [0,0,0,0,0,0,0x10,0,0x80,0,0,0x80,0x5F,0x9B,0x34,0xFB];
        match self {
            Self::U16(v) => b[2..4].copy_from_slice(&v.to_be_bytes()),
            Self::U32(v) => b[..4].copy_from_slice(&v.to_be_bytes()),
            Self::U128(v) => return v,
        }
        b
    }

    pub fn service_name(self) -> Option<&'static str> {
        let b = self.canonical();
        if b[4..] != [0,0,0x10,0,0x80,0,0,0x80,0x5F,0x9B,0x34,0xFB] { return None; }
        match u32::from_be_bytes(b[..4].try_into().unwrap()) {
            0x1800 => Some("Generic Access"),
            0x1801 => Some("Generic Attribute"),
            0x1805 => Some("Current Time"),
            0x1809 => Some("Health Thermometer"),
            0x180A => Some("Device Information"),
            0x180D => Some("Heart Rate"),
            0x180F => Some("Battery Service"),
            0x1812 => Some("Human Interface Device"),
            0x181A => Some("Environmental Sensing"),
            0x181C => Some("User Data"),
            0x1826 => Some("Fitness Machine"),
            _ => None,
        }
    }
}

impl std::fmt::Display for BleUuid {
    fn fmt(&self,f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::U16(v) => write!(f,"{:04X}",v),
            Self::U32(v) => write!(f,"{:08X}",v),
            Self::U128(b) => {
                for (i,v) in b.iter().enumerate() {
                    if matches!(i,4|6|8|10) { write!(f,"-")?; }
                    write!(f,"{:02X}",v)?;
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleUuidList {
    pub ad_type: u8,
    pub complete: Option<bool>,
    pub solicitation: bool,
    pub uuids: Vec<BleUuid>,
}

impl BleUuidList {
    pub fn decode(ad: &BleAdStructure) -> Result<Self, &'static str> {
        let (width,complete,solicitation) = match ad.ad_type {
            0x02 => (2,Some(false),false),
            0x03 => (2,Some(true),false),
            0x04 => (4,Some(false),false),
            0x05 => (4,Some(true),false),
            0x06 => (16,Some(false),false),
            0x07 => (16,Some(true),false),
            0x14 => (2,None,true),
            0x1F => (4,None,true),
            0x15 => (16,None,true),
            _ => return Err("Not a UUID list"),
        };
        if ad.data.len() % width != 0 { return Err("Truncated UUID list"); }
        let uuids = ad.data.chunks_exact(width).map(BleUuid::decode).collect::<Result<Vec<_>,_>>()?;
        Ok(Self { ad_type:ad.ad_type,complete,solicitation,uuids })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleServiceData {
    pub uuid: BleUuid,
    pub data: Vec<u8>,
}

impl BleServiceData {
    pub fn decode(ad: &BleAdStructure) -> Result<Self, &'static str> {
        let width = match ad.ad_type {
            0x16 => 2,
            0x20 => 4,
            0x21 => 16,
            _ => return Err("Not service data"),
        };
        if ad.data.len() < width { return Err("Truncated service UUID"); }
        Ok(Self { uuid:BleUuid::decode(&ad.data[..width])?,data:ad.data[width..].to_vec() })
    }
}

impl BleAdData {
    pub fn uuid_lists(&self) -> impl Iterator<Item=Result<BleUuidList,&'static str>> + '_ {
        self.structures.iter().filter(|a| matches!(a.ad_type,0x02..=0x07|0x14|0x15|0x1F)).map(BleUuidList::decode)
    }

    pub fn service_data(&self) -> impl Iterator<Item=Result<BleServiceData,&'static str>> + '_ {
        self.structures.iter().filter(|a| matches!(a.ad_type,0x16|0x20|0x21)).map(BleServiceData::decode)
    }
}

#[cfg(test)]
mod uuid_tests {
    use super::*;

    fn ad(kind:u8,data:&[u8]) -> BleAdStructure {
        BleAdStructure { offset:0,ad_type:kind,data:data.to_vec() }
    }

    #[test]
    fn uuid16() {
        let u = BleUuid::decode(&[0x0F,0x18]).unwrap();
        assert_eq!(u,BleUuid::U16(0x180F));
        assert_eq!(u.to_string(),"180F");
        assert_eq!(u.service_name(),Some("Battery Service"));
    }

    #[test]
    fn uuid32() {
        let u = BleUuid::decode(&[0x78,0x56,0x34,0x12]).unwrap();
        assert_eq!(u,BleUuid::U32(0x12345678));
        assert_eq!(u.to_string(),"12345678");
    }

    #[test]
    fn uuid128() {
        let u = BleUuid::decode(&[0xFF,0xEE,0xDD,0xCC,0xBB,0xAA,0x99,0x88,0x77,0x66,0x55,0x44,0x33,0x22,0x11,0]).unwrap();
        assert_eq!(u.to_string(),"00112233-4455-6677-8899-AABBCCDDEEFF");
        assert_eq!(u.service_name(),None);
    }

    #[test]
    fn uuid_canonical() {
        let a = BleUuid::U16(0x180F).canonical();
        assert_eq!(a,BleUuid::U32(0x180F).canonical());
        assert_eq!(BleUuid::U128(a).to_string(),"0000180F-0000-1000-8000-00805F9B34FB");
        assert_eq!(BleUuid::U128(a).service_name(),Some("Battery Service"));
    }

    #[test]
    fn uuid_invalid_width() {
        for n in [0,1,3,5,15,17] { assert!(BleUuid::decode(&vec![0;n]).is_err()); }
    }

    #[test]
    fn uuid_list_multiple() {
        let l = BleUuidList::decode(&ad(3,&[0x0F,0x18,0x0A,0x18])).unwrap();
        assert_eq!(l.complete,Some(true));
        assert_eq!(l.uuids,vec![BleUuid::U16(0x180F),BleUuid::U16(0x180A)]);
    }

    #[test]
    fn uuid_list_incomplete() {
        let l = BleUuidList::decode(&ad(4,&[1,2,3,4])).unwrap();
        assert_eq!(l.complete,Some(false));
        assert_eq!(l.uuids,vec![BleUuid::U32(0x04030201)]);
    }

    #[test]
    fn uuid_list_solicitation() {
        for (kind,width) in [(0x14,2),(0x1F,4),(0x15,16)] {
            let l = BleUuidList::decode(&ad(kind,&vec![0;width])).unwrap();
            assert!(l.solicitation);
            assert_eq!(l.complete,None);
            assert_eq!(l.uuids.len(),1);
        }
    }

    #[test]
    fn uuid_list_malformed() {
        for (kind,width) in [(3,2),(5,4),(7,16)] {
            assert!(BleUuidList::decode(&ad(kind,&vec![0;width-1])).is_err());
        }
        assert!(BleUuidList::decode(&ad(9,&[])).is_err());
    }

    #[test]
    fn service_data16() {
        let s = BleServiceData::decode(&ad(0x16,&[0xAA,0xFE,0x10,0x20])).unwrap();
        assert_eq!(s.uuid,BleUuid::U16(0xFEAA));
        assert_eq!(s.data,vec![0x10,0x20]);
    }

    #[test]
    fn service_data32() {
        let s = BleServiceData::decode(&ad(0x20,&[1,2,3,4,5])).unwrap();
        assert_eq!(s.uuid,BleUuid::U32(0x04030201));
        assert_eq!(s.data,vec![5]);
    }

    #[test]
    fn service_data128() {
        let mut b = vec![0;16];
        b.extend_from_slice(&[0xAA,0xBB]);
        let s = BleServiceData::decode(&ad(0x21,&b)).unwrap();
        assert_eq!(s.uuid,BleUuid::U128([0;16]));
        assert_eq!(s.data,vec![0xAA,0xBB]);
    }

    #[test]
    fn service_data_invalid() {
        for (kind,width) in [(0x16,2),(0x20,4),(0x21,16)] {
            assert!(BleServiceData::decode(&ad(kind,&vec![0;width-1])).is_err());
        }
        assert!(BleServiceData::decode(&ad(9,&[])).is_err());
    }

    #[test]
    fn uuid_ad_iterators() {
        let a = BleAdData::parse(&[3,3,0x0F,0x18,4,0x16,0xAA,0xFE,0x10,2,1,6]);
        assert_eq!(a.uuid_lists().count(),1);
        assert_eq!(a.service_data().count(),1);
        assert_eq!(a.uuid_lists().next().unwrap().unwrap().uuids[0],BleUuid::U16(0x180F));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleLocalName {
    pub name: String,
    pub complete: bool,
    pub valid_utf8: bool,
    pub raw: Vec<u8>,
}

impl BleLocalName {
    pub fn decode(ad: &BleAdStructure) -> Result<Self, &'static str> {
        if !matches!(ad.ad_type,0x08|0x09) { return Err("Not a local name"); }
        Ok(Self {
            name: String::from_utf8_lossy(&ad.data).into_owned(),
            complete: ad.ad_type == 0x09,
            valid_utf8: std::str::from_utf8(&ad.data).is_ok(),
            raw: ad.data.clone(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BleAdvertisingFlags {
    pub raw: u8,
    pub limited_discoverable: bool,
    pub general_discoverable: bool,
    pub bredr_not_supported: bool,
    pub simultaneous_controller: bool,
    pub simultaneous_host: bool,
    pub reserved: u8,
}

impl BleAdvertisingFlags {
    pub fn decode(ad: &BleAdStructure) -> Result<Self, &'static str> {
        if ad.ad_type != 0x01 || ad.data.len() != 1 { return Err("Invalid advertising flags"); }
        let b = ad.data[0];
        Ok(Self {
            raw:b,
            limited_discoverable:b & 1 != 0,
            general_discoverable:b & 2 != 0,
            bredr_not_supported:b & 4 != 0,
            simultaneous_controller:b & 8 != 0,
            simultaneous_host:b & 16 != 0,
            reserved:b & 0xE0,
        })
    }
}

impl BleAdData {
    pub fn local_names(&self) -> impl Iterator<Item=BleLocalName> + '_ {
        self.structures.iter().filter(|a| matches!(a.ad_type,0x08|0x09)).filter_map(|a| BleLocalName::decode(a).ok())
    }

    pub fn local_name(&self) -> Option<BleLocalName> {
        self.local_names().filter(|n| !n.raw.is_empty()).max_by_key(|n| (n.complete,n.valid_utf8,n.raw.len()))
    }

    pub fn flags(&self) -> Option<Result<BleAdvertisingFlags,&'static str>> {
        self.find(0x01).map(BleAdvertisingFlags::decode)
    }

    pub fn tx_power_dbm(&self) -> Option<Result<i8,&'static str>> {
        self.find(0x0A).map(|a| {
            if a.data.len() != 1 { return Err("Invalid TX power length"); }
            let v = a.data[0] as i8;
            if !(-127..=127).contains(&v) { return Err("Invalid TX power value"); }
            Ok(v)
        })
    }

    pub fn appearance(&self) -> Option<Result<u16,&'static str>> {
        self.find(0x19).map(|a| {
            if a.data.len() != 2 { return Err("Invalid appearance length"); }
            Ok(u16::from_le_bytes([a.data[0],a.data[1]]))
        })
    }

    pub fn advertising_interval_units(&self) -> Option<Result<u16,&'static str>> {
        self.find(0x1A).map(|a| {
            if a.data.len() != 2 { return Err("Invalid advertising interval length"); }
            Ok(u16::from_le_bytes([a.data[0],a.data[1]]))
        })
    }

    pub fn advertising_interval_ms(&self) -> Option<Result<f64,&'static str>> {
        self.advertising_interval_units().map(|r| r.map(|v| v as f64 * 0.625))
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;

    #[test]
    fn complete_name() {
        let a = BleAdData::parse(&[5,9,84,69,83,84]);
        let n = a.local_name().unwrap();
        assert_eq!(n.name,"TEST");
        assert!(n.complete && n.valid_utf8);
    }

    #[test]
    fn shortened_name() {
        let a = BleAdData::parse(&[3,8,65,66]);
        let n = a.local_name().unwrap();
        assert_eq!(n.name,"AB");
        assert!(!n.complete);
    }

    #[test]
    fn name_priority() {
        let a = BleAdData::parse(&[3,9,65,66,5,8,65,66,67,68]);
        assert_eq!(a.local_name().unwrap().name,"AB");
        assert_eq!(a.local_names().count(),2);
    }

    #[test]
    fn name_invalid_utf8() {
        let a = BleAdData::parse(&[3,9,0xFF,0xFE]);
        let n = a.local_name().unwrap();
        assert!(!n.valid_utf8);
        assert_eq!(n.raw,vec![0xFF,0xFE]);
        assert!(!n.name.is_empty());
    }

    #[test]
    fn name_unicode() {
        let a = BleAdData::parse(&[3,9,0xC3,0xA9]);
        let n = a.local_name().unwrap();
        assert!(n.valid_utf8);
        assert_eq!(n.name,"\u{00E9}");
    }

    #[test]
    fn name_empty_ignored() {
        let a = BleAdData::parse(&[1,9,3,8,65,66]);
        assert_eq!(a.local_name().unwrap().name,"AB");
        assert!(BleAdData::parse(&[1,9]).local_name().is_none());
    }

    #[test]
    fn flags_common() {
        let a = BleAdData::parse(&[2,1,6]);
        let f = a.flags().unwrap().unwrap();
        assert_eq!(f.raw,6);
        assert!(f.general_discoverable && f.bredr_not_supported);
        assert!(!f.limited_discoverable);
        assert_eq!(f.reserved,0);
    }

    #[test]
    fn flags_all_bits() {
        let a = BleAdData::parse(&[2,1,0xFF]);
        let f = a.flags().unwrap().unwrap();
        assert!(f.limited_discoverable && f.general_discoverable && f.bredr_not_supported && f.simultaneous_controller && f.simultaneous_host);
        assert_eq!(f.reserved,0xE0);
    }

    #[test]
    fn flags_invalid() {
        assert!(BleAdData::parse(&[1,1]).flags().unwrap().is_err());
        assert!(BleAdData::parse(&[3,1,6,7]).flags().unwrap().is_err());
    }

    #[test]
    fn tx_power_signed() {
        for (raw,expected) in [(0xEC,-20i8),(0,0),(8,8),(0x81,-127)] {
            assert_eq!(BleAdData::parse(&[2,0x0A,raw]).tx_power_dbm().unwrap().unwrap(),expected);
        }
    }

    #[test]
    fn tx_power_invalid() {
        assert!(BleAdData::parse(&[1,0x0A]).tx_power_dbm().unwrap().is_err());
        assert!(BleAdData::parse(&[2,0x0A,0x80]).tx_power_dbm().unwrap().is_err());
        assert!(BleAdData::parse(&[3,0x0A,1,2]).tx_power_dbm().unwrap().is_err());
    }

    #[test]
    fn appearance_little_endian() {
        assert_eq!(BleAdData::parse(&[3,0x19,0xC1,0x03]).appearance().unwrap().unwrap(),0x03C1);
    }

    #[test]
    fn appearance_invalid() {
        assert!(BleAdData::parse(&[2,0x19,1]).appearance().unwrap().is_err());
    }

    #[test]
    fn advertising_interval() {
        let a = BleAdData::parse(&[3,0x1A,0xA0,0]);
        assert_eq!(a.advertising_interval_units().unwrap().unwrap(),160);
        assert_eq!(a.advertising_interval_ms().unwrap().unwrap(),100.0);
    }

    #[test]
    fn advertising_interval_invalid() {
        assert!(BleAdData::parse(&[2,0x1A,1]).advertising_interval_ms().unwrap().is_err());
    }

    #[test]
    fn metadata_absent() {
        let a = BleAdData::parse(&[]);
        assert!(a.local_name().is_none());
        assert!(a.flags().is_none());
        assert!(a.tx_power_dbm().is_none());
        assert!(a.appearance().is_none());
        assert!(a.advertising_interval_ms().is_none());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleDecodedPacket {
    pub packet: BlePacket,
    pub header: BlePduHeader,
    pub crc_valid: bool,
    pub crc_received: u32,
    pub crc_calculated: u32,
    pub addresses: BleAddresses,
    pub advertising: Option<BleAdData>,
    pub local_name: Option<BleLocalName>,
    pub manufacturers: Vec<BleManufacturerData>,
    pub uuid_lists: Vec<BleUuidList>,
    pub service_data: Vec<BleServiceData>,
    pub flags: Option<BleAdvertisingFlags>,
    pub tx_power_dbm: Option<i8>,
    pub appearance: Option<u16>,
    pub advertising_interval_units: Option<u16>,
    pub errors: Vec<String>,
}

fn collect_decoded<T>(values: impl Iterator<Item=Result<T,&'static str>>, errors: &mut Vec<String>) -> Vec<T> {
    values.filter_map(|r| match r {
        Ok(v) => Some(v),
        Err(e) => { errors.push(e.to_string()); None }
    }).collect()
}

fn optional_decoded<T>(value: Option<Result<T,&'static str>>, errors: &mut Vec<String>) -> Option<T> {
    match value {
        Some(Ok(v)) => Some(v),
        Some(Err(e)) => { errors.push(e.to_string()); None }
        None => None,
    }
}

impl BleDecodedPacket {
    pub fn decode(packet: &BlePacket) -> Result<Self,&'static str> {
        if packet.data.len() < 5 { return Err("Truncated BLE packet"); }
        let header = packet.header()?;
        if packet.data.len() != header.payload_length as usize + 5 { return Err("Invalid BLE PDU length"); }
        let crc_received = packet.crc24_received();
        let crc_calculated = packet.crc24_calculated();
        let crc_valid = crc_received == crc_calculated;
        let mut errors = Vec::new();
        if !crc_valid { errors.push("CRC24 mismatch".to_string()); }
        let addresses = match packet.addresses() {
            Ok(v) => v,
            Err(e) => { errors.push(e.to_string()); BleAddresses::default() }
        };
        let advertising = match packet.advertising_data() {
            Ok(v) => v,
            Err(e) => { errors.push(e.to_string()); None }
        };
        let mut result = Self {
            packet:packet.clone(),header,crc_valid,crc_received,crc_calculated,addresses,advertising,
            local_name:None,manufacturers:Vec::new(),uuid_lists:Vec::new(),service_data:Vec::new(),
            flags:None,tx_power_dbm:None,appearance:None,advertising_interval_units:None,errors,
        };
        if let Some(ad) = &result.advertising {
            if !ad.is_well_formed() { result.errors.push("Malformed advertising data".to_string()); }
            result.local_name = ad.local_name();
            result.manufacturers = collect_decoded(ad.manufacturer_data(),&mut result.errors);
            result.uuid_lists = collect_decoded(ad.uuid_lists(),&mut result.errors);
            result.service_data = collect_decoded(ad.service_data(),&mut result.errors);
            result.flags = optional_decoded(ad.flags(),&mut result.errors);
            result.tx_power_dbm = optional_decoded(ad.tx_power_dbm(),&mut result.errors);
            result.appearance = optional_decoded(ad.appearance(),&mut result.errors);
            result.advertising_interval_units = optional_decoded(ad.advertising_interval_units(),&mut result.errors);
            if result.local_name.as_ref().is_some_and(|n| !n.valid_utf8) { result.errors.push("Invalid UTF-8 local name".to_string()); }
        }
        Ok(result)
    }

    pub fn transmitter(&self) -> Option<BleAddress> {
        match self.header.pdu_type {
            BlePduType::ScanReq => self.addresses.scanner,
            BlePduType::ConnectInd => self.addresses.initiator,
            _ => self.addresses.advertiser,
        }
    }

    pub fn advertising_interval_ms(&self) -> Option<f64> {
        self.advertising_interval_units.map(|v| v as f64 * 0.625)
    }

    pub fn is_clean(&self) -> bool { self.crc_valid && self.errors.is_empty() }
}

#[cfg(test)]
mod integrated_tests {
    use super::*;

    fn packet(kind:u8,payload:&[u8]) -> BlePacket {
        let mut data = vec![kind,payload.len() as u8];
        data.extend_from_slice(payload);
        let crc = crc24_ble(&data).to_le_bytes();
        data.extend_from_slice(&crc[..3]);
        BlePacket { frame_id:1,queue_dropped:0,channel:37,flags:1,rssi_dbm:-55,receiver_metadata:39,data }
    }

    fn adv(ad:&[u8]) -> BlePacket {
        let mut p = vec![1,2,3,4,5,6];
        p.extend_from_slice(ad);
        packet(0,&p)
    }

    #[test]
    fn integrated_advertising() {
        let p = adv(&[2,1,6,5,9,84,69,83,84,3,3,0x0F,0x18,4,0xFF,0x4C,0,0xAA,2,0x0A,0xEC]);
        let d = BleDecodedPacket::decode(&p).unwrap();
        assert!(d.is_clean());
        assert_eq!(d.packet,p);
        assert_eq!(d.transmitter().unwrap().to_string(),"06:05:04:03:02:01");
        assert_eq!(d.local_name.unwrap().name,"TEST");
        assert_eq!(d.manufacturers[0].company_id,0x004C);
        assert_eq!(d.uuid_lists[0].uuids[0],BleUuid::U16(0x180F));
        assert_eq!(d.flags.unwrap().raw,6);
        assert_eq!(d.tx_power_dbm,Some(-20));
    }

    #[test]
    fn integrated_real_packet() {
        let p = BlePacket { frame_id:1,queue_dropped:0,channel:37,flags:1,rssi_dbm:-55,receiver_metadata:39,data:vec![0x20,0x21,0xCB,0x76,0x58,0x56,0xC2,0xED,2,1,5,3,3,0,0xFF,8,0x1B,0xCB,0x76,0x58,0x56,0xC2,0xED,0x66,0x0A,0xFF,0x42,0x4C,0x42,0x4C,0x55,0x45,0x54,0x54,0x49,0x2D,6,0x0C] };
        let d = BleDecodedPacket::decode(&p).unwrap();
        assert!(d.is_clean());
        assert_eq!(d.crc_received,0x0C062D);
        assert_eq!(d.transmitter().unwrap().to_string(),"ED:C2:56:58:76:CB");
        assert_eq!(d.manufacturers[0].company_id,0x4C42);
        assert_eq!(d.manufacturers[0].data,b"BLUETTI");
        assert_eq!(d.uuid_lists[0].uuids[0],BleUuid::U16(0xFF00));
    }

    #[test]
    fn integrated_bad_crc() {
        let mut p = adv(&[2,1,6]);
        let last = p.data.len()-1;
        p.data[last] ^= 1;
        let d = BleDecodedPacket::decode(&p).unwrap();
        assert!(!d.crc_valid && !d.is_clean());
        assert_eq!(d.flags.unwrap().raw,6);
    }

    #[test]
    fn integrated_malformed_ad() {
        let d = BleDecodedPacket::decode(&adv(&[2,1,6,8,9,65])).unwrap();
        assert!(d.crc_valid);
        assert!(!d.is_clean());
        assert_eq!(d.flags.unwrap().raw,6);
        assert!(d.advertising.unwrap().malformed_offset.is_some());
    }

    #[test]
    fn integrated_invalid_fields() {
        let d = BleDecodedPacket::decode(&adv(&[2,0xFF,0x4C,2,3,0x18,1,0x0A,3,9,65,66])).unwrap();
        assert!(d.crc_valid);
        assert_eq!(d.errors.len(),3);
        assert_eq!(d.local_name.unwrap().name,"AB");
        assert!(d.manufacturers.is_empty() && d.uuid_lists.is_empty());
        assert_eq!(d.tx_power_dbm,None);
    }

    #[test]
    fn integrated_scan_request() {
        let d = BleDecodedPacket::decode(&packet(3,&[1,2,3,4,5,6,7,8,9,10,11,12])).unwrap();
        assert!(d.is_clean());
        assert!(d.advertising.is_none());
        assert_eq!(d.transmitter(),d.addresses.scanner);
        assert_ne!(d.transmitter(),d.addresses.advertiser);
    }

    #[test]
    fn integrated_connect_request() {
        let mut p = vec![1,2,3,4,5,6,7,8,9,10,11,12];
        p.resize(34,0);
        let d = BleDecodedPacket::decode(&packet(5,&p)).unwrap();
        assert_eq!(d.transmitter(),d.addresses.initiator);
        assert!(d.advertising.is_none());
    }

    #[test]
    fn integrated_service_metadata() {
        let d = BleDecodedPacket::decode(&adv(&[4,0x16,0xAA,0xFE,0x10,3,0x19,0xC1,3,3,0x1A,0xA0,0])).unwrap();
        assert!(d.is_clean());
        assert_eq!(d.service_data[0].uuid,BleUuid::U16(0xFEAA));
        assert_eq!(d.appearance,Some(0x03C1));
        assert_eq!(d.advertising_interval_ms(),Some(100.0));
    }

    #[test]
    fn integrated_invalid_length() {
        let mut p = adv(&[]);
        p.data[1] = 20;
        assert!(BleDecodedPacket::decode(&p).is_err());
        p.data.clear();
        assert!(BleDecodedPacket::decode(&p).is_err());
    }

    #[test]
    fn integrated_unknown_pdu() {
        let d = BleDecodedPacket::decode(&packet(0x0F,&[1,2,3])).unwrap();
        assert_eq!(d.header.pdu_type,BlePduType::Unknown(15));
        assert!(d.transmitter().is_none() && d.advertising.is_none());
        assert!(d.crc_valid);
    }

    #[test]
    fn integrated_empty_ad() {
        let d = BleDecodedPacket::decode(&adv(&[])).unwrap();
        assert!(d.is_clean());
        assert!(d.local_name.is_none());
        assert!(d.advertising.unwrap().structures.is_empty());
    }

    #[test]
    fn integrated_invalid_utf8() {
        let d = BleDecodedPacket::decode(&adv(&[3,9,0xFF,0xFE])).unwrap();
        assert!(!d.is_clean());
        assert_eq!(d.local_name.unwrap().raw,vec![0xFF,0xFE]);
    }
}
