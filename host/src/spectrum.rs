use crate::protocol::Frame;
pub const POINTS: usize = 40;
pub const INVALID_RSSI: i8 = -128;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spectrum {
    pub count: u32,
    pub sweep_us: u32,
    pub dropped: u32,
    pub start_mhz: u16,
    pub step_mhz: u8,
    pub min: [i8; POINTS],
    pub avg: [i8; POINTS],
    pub max: [i8; POINTS],
    pub hold: [i8; POINTS],
    pub errors: [u8; POINTS],
}
impl Spectrum {
    pub fn decode(f: &Frame) -> Result<Self, &'static str> {
        let p = &f.payload;
        if f.kind != 0x90 || p.len() != 216 {
            return Err("Invalid spectrum frame");
        }
        let count = u32::from_le_bytes(p[0..4].try_into().unwrap());
        let start_mhz = u16::from_le_bytes(p[12..14].try_into().unwrap());
        if start_mhz != 2402 || p[14] != 2 || p[15] != 40 || f.seq != count as u16 {
            return Err("Invalid spectrum metadata");
        }
        Ok(Self {
            count,
            sweep_us: u32::from_le_bytes(p[4..8].try_into().unwrap()),
            dropped: u32::from_le_bytes(p[8..12].try_into().unwrap()),
            start_mhz,
            step_mhz: p[14],
            min: std::array::from_fn(|i| p[16 + i] as i8),
            avg: std::array::from_fn(|i| p[56 + i] as i8),
            max: std::array::from_fn(|i| p[96 + i] as i8),
            hold: std::array::from_fn(|i| p[136 + i] as i8),
            errors: p[176..216].try_into().unwrap(),
        })
    }
    pub fn frequency(&self, i: usize) -> Option<u16> {
        if i < POINTS {
            Some(self.start_mhz + self.step_mhz as u16 * i as u16)
        } else {
            None
        }
    }
    pub fn valid(&self, i: usize) -> bool {
        i < POINTS
            && self.errors[i] == 0
            && ![self.min[i], self.avg[i], self.max[i], self.hold[i]].contains(&INVALID_RSSI)
            && self.min[i] <= self.avg[i]
            && self.avg[i] <= self.max[i]
            && self.max[i] <= self.hold[i]
    }
    pub fn peak(&self) -> Option<(u16, i8)> {
        (0..POINTS)
            .filter(|&i| self.valid(i))
            .max_by_key(|&i| self.max[i])
            .map(|i| (self.frequency(i).unwrap(), self.max[i]))
    }
    pub fn valid_points(&self) -> usize {
        (0..POINTS).filter(|&i| self.valid(i)).count()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Frame {
        let mut p = vec![0; 216];
        p[0..4].copy_from_slice(&123u32.to_le_bytes());
        p[4..8].copy_from_slice(&110000u32.to_le_bytes());
        p[8..12].copy_from_slice(&488u32.to_le_bytes());
        p[12..14].copy_from_slice(&2402u16.to_le_bytes());
        p[14] = 2;
        p[15] = 40;
        p[16..56].fill((-98i8) as u8);
        p[56..96].fill((-95i8) as u8);
        p[96..136].fill((-90i8) as u8);
        p[136..176].fill((-80i8) as u8);
        p[125] = (-47i8) as u8;
        p[165] = (-45i8) as u8;
        Frame {
            kind: 0x90,
            seq: 123,
            payload: p,
        }
    }
    #[test]
    fn decode_metadata() {
        let s = Spectrum::decode(&sample()).unwrap();
        assert_eq!((s.count, s.sweep_us, s.dropped), (123, 110000, 488));
    }
    #[test]
    fn frequencies() {
        let s = Spectrum::decode(&sample()).unwrap();
        assert_eq!(s.frequency(0), Some(2402));
        assert_eq!(s.frequency(39), Some(2480));
        assert_eq!(s.frequency(40), None);
    }
    #[test]
    fn signed_rssi() {
        let s = Spectrum::decode(&sample()).unwrap();
        assert_eq!(s.min[0], -98);
        assert_eq!(s.avg[0], -95);
        assert_eq!(s.valid_points(), 40);
    }
    #[test]
    fn peak() {
        assert_eq!(
            Spectrum::decode(&sample()).unwrap().peak(),
            Some((2460, -47))
        );
    }
    #[test]
    fn invalid_rssi() {
        let mut f = sample();
        f.payload[16] = 0x80;
        assert_eq!(Spectrum::decode(&f).unwrap().valid_points(), 39);
    }
    #[test]
    fn rf_error() {
        let mut f = sample();
        f.payload[176] = 3;
        assert_eq!(Spectrum::decode(&f).unwrap().valid_points(), 39);
    }
    #[test]
    fn invalid_order() {
        let mut f = sample();
        f.payload[16] = (-50i8) as u8;
        assert_eq!(Spectrum::decode(&f).unwrap().valid_points(), 39);
    }
    #[test]
    fn bad_length() {
        let mut f = sample();
        f.payload.pop();
        assert!(Spectrum::decode(&f).is_err());
    }
    #[test]
    fn bad_sequence() {
        let mut f = sample();
        f.seq = 124;
        assert!(Spectrum::decode(&f).is_err());
    }
    #[test]
    fn bad_metadata() {
        let mut f = sample();
        f.payload[15] = 39;
        assert!(Spectrum::decode(&f).is_err());
    }
}
