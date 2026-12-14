use crate::ble::BleUuid;
use crate::ble_devices::BleDeviceMetadata;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identification {
    pub kind: &'static str,
    pub confidence: &'static str,
    pub source: &'static str,
}
impl Identification {
    fn new(kind: &'static str, confidence: &'static str, source: &'static str) -> Self {
        Self {
            kind,
            confidence,
            source,
        }
    }
}

impl BleDeviceMetadata {
    pub fn identify(&self) -> Identification {
        // Bluetooth SIG Assigned Numbers, Appearance and service UUIDs.
        let kind = match self.appearance.unwrap_or(0) {
            0x0040 => "Phone",
            0x0080..=0x008f => "Computer",
            0x00c0..=0x00c2 => "Watch",
            0x03c1 => "Keyboard",
            0x03c2 => "Mouse",
            0x03c3 => "Joystick",
            0x03c4 => "Gamepad",
            0x0841 | 0x0843 | 0x0844 => "Speaker",
            0x0842 => "Soundbar",
            0x0845 => "Speakerphone",
            0x0c80 => "Scale",
            0x0340 | 0x0341 => "Heart rate sensor",
            _ => "",
        };
        if !kind.is_empty() {
            return Identification::new(kind, "High", "BLE Appearance");
        }
        let has = |id| {
            let key = BleUuid::U16(id).canonical();
            self.service_uuids.contains_key(&key) || self.service_data.contains_key(&key)
        };
        if has(0x181d) {
            return Identification::new("Scale", "Medium", "Weight Scale service");
        }
        let hid = has(0x1812) || self.appearance == Some(0x03c0);
        let name = self
            .local_name
            .as_ref()
            .filter(|n| n.valid_utf8 && n.complete)
            .map(|n| n.name.to_ascii_lowercase())
            .unwrap_or_default();
        if name == "soundcore pro" || name == "soundcore pro+" {
            return Identification::new("Speaker", "Low", "Advertised model name");
        }
        if crate::vendor::brand_hint(&name).is_some() {
            return Identification::new("Scale", "Low", "Advertised model name");
        }
        for (word, label) in [
            ("mouse", "Mouse"),
            ("keyboard", "Keyboard"),
            ("gamepad", "Gamepad"),
            ("speaker", "Speaker"),
            ("soundbar", "Soundbar"),
            ("headphones", "Headphones"),
            ("earbuds", "Earbuds"),
            ("watch", "Watch"),
            ("scale", "Scale"),
        ] {
            if name
                .split(|c: char| !c.is_alphanumeric())
                .any(|v| v == word)
            {
                if hid && matches!(word, "mouse" | "keyboard" | "gamepad") {
                    return Identification::new(label, "Medium", "HID and advertised name");
                }
                if !hid {
                    return Identification::new(label, "Low", "Advertised name");
                }
            }
        }
        if hid {
            return Identification::new("Input device", "Medium", "Generic HID");
        }
        if has(0x180d) {
            return Identification::new("Heart rate sensor", "Medium", "Heart Rate service");
        }
        if has(0x181a) {
            return Identification::new("Sensor", "Medium", "Environmental Sensing service");
        }
        Identification::new("Unknown", "Unknown", "No specific type advertised")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_wins_and_hid_is_generic() {
        let mut m = BleDeviceMetadata::default();
        assert_eq!(m.identify().kind, "Unknown");
        let id = BleUuid::U16(0x1812);
        m.service_uuids.insert(id.canonical(), id);
        assert_eq!(m.identify().kind, "Input device");
        for (code, kind) in [
            (0x03c2, "Mouse"),
            (0x0841, "Speaker"),
            (0x03c1, "Keyboard"),
            (0x0c80, "Scale"),
        ] {
            m.appearance = Some(code);
            assert_eq!(m.identify().kind, kind);
            assert_eq!(m.identify().confidence, "High");
        }
    }
}
