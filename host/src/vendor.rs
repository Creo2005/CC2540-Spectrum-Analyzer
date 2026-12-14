//! Offline registries. See assets/SOURCES.txt for provenance and licensing.
use crate::ble::{BleAddress, BleAddressType};
use std::collections::HashMap;
use std::sync::LazyLock;

static COMPANIES: LazyLock<HashMap<u16, &str>> = LazyLock::new(|| {
    include_str!("../assets/companies.tsv")
        .lines()
        .map(|row| {
            let (id, name) = row.split_once('\t').unwrap();
            (u16::from_str_radix(id, 16).unwrap(), name)
        })
        .collect()
});

static PREFIXES: LazyLock<HashMap<(u8, u64), &str>> = LazyLock::new(|| {
    include_str!("../assets/mac.tsv")
        .lines()
        .map(|row| {
            let (id, name) = row.split_once('\t').unwrap();
            (
                (id.len() as u8 * 4, u64::from_str_radix(id, 16).unwrap()),
                name,
            )
        })
        .collect()
});

pub fn company(id: u16) -> Option<&'static str> {
    COMPANIES.get(&id).copied()
}

pub fn owner(address: BleAddress) -> Option<&'static str> {
    if address.address_type != BleAddressType::Public || address.bytes[0] & 3 != 0 {
        return None;
    }
    let value = address
        .bytes
        .into_iter()
        .fold(0u64, |a, b| a << 8 | b as u64);
    [36, 28, 24]
        .into_iter()
        .find_map(|bits| PREFIXES.get(&(bits, value >> (48 - bits))).copied())
}

pub fn brand_hint(name: &str) -> Option<&'static str> {
    let name = name.trim();
    ["MI_SCALE", "MI SCALE", "MIBCS", "MIBFS"]
        .iter()
        .any(|v| name.eq_ignore_ascii_case(v))
        .then_some("Xiaomi")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_brand_and_company_are_distinct() {
        assert_eq!(brand_hint("mi_scale"), Some("Xiaomi"));
        assert_eq!(brand_hint("mi_scale_other"), None);
        assert!(company(0x157).unwrap().starts_with("Huami"));
        assert_eq!(company(0x27d), Some("Huawei"));
        assert_eq!(company(0x38f), Some("Xiaomi"));
        assert_eq!(company(0xffff), None);
    }
    #[test]
    fn only_public_universal_mac() {
        let mut a = BleAddress::decode(&[3, 2, 1, 0xb9, 0x6f, 0x28], false).unwrap();
        assert!(owner(a).unwrap().contains("Nokia"));
        a.address_type = BleAddressType::RandomStatic;
        assert_eq!(owner(a), None);
        a.address_type = BleAddressType::Public;
        a.bytes[0] |= 2;
        assert_eq!(owner(a), None);
    }
}
