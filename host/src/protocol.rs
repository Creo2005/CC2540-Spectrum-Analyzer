pub const MAX_PAYLOAD: usize = 512;
pub const VERSION: u8 = 1;

pub mod ble {
    pub const CAPABILITY: u16 = 0x0004;
    pub const START: u8 = 0x10;
    pub const STOP: u8 = 0x11;
    pub const GET_STATUS: u8 = 0x12;
    pub const GET_ISR_STATUS: u8 = 0x13;
    pub const GET_CHANNEL_STATUS: u8 = 0x14;
    pub const PACKET: u8 = 0x91;
    pub const STATUS: u8 = 0x92;
    pub const ISR_STATUS: u8 = 0x93;
    pub const CHANNEL_STATUS: u8 = 0x94;
    pub const ACK: u8 = 0xF0;
    pub const ERROR: u8 = 0xF1;
    pub const PACKET_HEADER_LEN: usize = 14;
    pub const PACKET_MIN_DATA: usize = 5;
    pub const PACKET_MAX_DATA: usize = 68;
    pub const STATUS_LEN: usize = 44;
    pub const ISR_STATUS_LEN: usize = 32;
    pub const CHANNEL_STATUS_LEN: usize = 60;
    pub const CHANNELS: [u8; 3] = [37, 38, 39];
    pub const FREQUENCIES_MHZ: [u16; 3] = [2402, 2426, 2480];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub seq: u16,
    pub payload: Vec<u8>,
}
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
impl Frame {
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err("Payload too large");
        }
        let mut out = vec![0xaa, 0x55, VERSION, self.kind];
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&(self.payload.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.payload);
        let crc = crc16(&out[2..]);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }
}
#[derive(Default)]
pub struct Parser {
    buf: Vec<u8>,
    pub crc_errors: u64,
    pub header_errors: u64,
}
impl Parser {
    pub fn feed(&mut self, data: &[u8]) -> Vec<Frame> {
        self.buf.extend_from_slice(data);
        let mut frames = Vec::new();
        loop {
            if self.buf.len() < 2 {
                break;
            }
            if self.buf[..2] != [0xaa, 0x55] {
                self.buf.remove(0);
                continue;
            }
            if self.buf.len() < 8 {
                break;
            }
            let n = u16::from_le_bytes([self.buf[6], self.buf[7]]) as usize;
            if self.buf[2] != VERSION || n > MAX_PAYLOAD {
                self.header_errors += 1;
                self.buf.remove(0);
                continue;
            }
            let total = n + 10;
            if self.buf.len() < total {
                break;
            }
            let expected = u16::from_le_bytes([self.buf[total - 2], self.buf[total - 1]]);
            if crc16(&self.buf[2..total - 2]) != expected {
                self.crc_errors += 1;
                self.buf.remove(0);
                continue;
            }
            frames.push(Frame {
                kind: self.buf[3],
                seq: u16::from_le_bytes([self.buf[4], self.buf[5]]),
                payload: self.buf[8..total - 2].to_vec(),
            });
            self.buf.drain(..total);
        }
        frames
    }
    pub fn reset(&mut self) {
        self.buf.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(n: usize) -> Frame {
        Frame {
            kind: 0x90,
            seq: 0x1234,
            payload: (0..n).map(|i| i as u8).collect(),
        }
    }
    #[test]
    fn crc_reference() {
        assert_eq!(crc16(b"123456789"), 0x29b1);
    }
    #[test]
    fn empty_payload() {
        let f = frame(0);
        let mut p = Parser::default();
        assert_eq!(p.feed(&f.encode().unwrap()), vec![f]);
    }
    #[test]
    fn max_payload() {
        let f = frame(512);
        let mut p = Parser::default();
        assert_eq!(p.feed(&f.encode().unwrap()), vec![f]);
    }
    #[test]
    fn oversized_payload() {
        assert!(frame(513).encode().is_err());
    }
    #[test]
    fn fragmented_frame() {
        let f = frame(216);
        let mut p = Parser::default();
        let mut result = Vec::new();
        for b in f.encode().unwrap() {
            result.extend(p.feed(&[b]));
        }
        assert_eq!(result, vec![f]);
    }
    #[test]
    fn multiple_frames() {
        let a = frame(0);
        let b = frame(216);
        let mut data = a.encode().unwrap();
        data.extend(b.encode().unwrap());
        assert_eq!(Parser::default().feed(&data), vec![a, b]);
    }
    #[test]
    fn corrupt_crc_recovery() {
        let f = frame(0);
        let mut data = f.encode().unwrap();
        data[8] ^= 1;
        data.extend(f.encode().unwrap());
        let mut p = Parser::default();
        assert_eq!(p.feed(&data), vec![f]);
        assert_eq!(p.crc_errors, 1);
    }
    #[test]
    fn noise_recovery() {
        let f = frame(16);
        let mut data = vec![0, 255, 0x55, 0xaa];
        data.extend(f.encode().unwrap());
        assert_eq!(Parser::default().feed(&data), vec![f]);
    }
    #[test]
    fn invalid_version() {
        let f = frame(0);
        let mut data = f.encode().unwrap();
        data[2] = 2;
        data.extend(f.encode().unwrap());
        let mut p = Parser::default();
        assert_eq!(p.feed(&data), vec![f]);
        assert_eq!(p.header_errors, 1);
    }
    #[test]
    fn invalid_length() {
        let f = frame(0);
        let mut data = vec![0xaa, 0x55, 1, 1, 0, 0, 1, 2];
        data.extend(f.encode().unwrap());
        let mut p = Parser::default();
        assert_eq!(p.feed(&data), vec![f]);
        assert_eq!(p.header_errors, 1);
    }
    #[test]
    fn reset_partial() {
        let f = frame(216);
        let data = f.encode().unwrap();
        let mut p = Parser::default();
        assert!(p.feed(&data[..15]).is_empty());
        p.reset();
        assert_eq!(p.feed(&data), vec![f]);
    }
}
