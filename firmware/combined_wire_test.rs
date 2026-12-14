use cc2540_spectrum::{ble, protocol, spectrum};
fn main() {
    let data = std::fs::read("wire.bin").unwrap();
    assert_eq!(data.len(), 261);
    let mut parser = protocol::Parser::default();
    let frames: Vec<_> = data.chunks(64).flat_map(|chunk| parser.feed(chunk)).collect();
    assert_eq!((frames.len(), parser.crc_errors, parser.header_errors), (2,0,0));
    let s = spectrum::Spectrum::decode(&frames[0]).unwrap();
    assert_eq!((s.count, s.sweep_us, s.dropped), (65538, 88000, 1));
    assert_eq!((s.min[0], s.avg[0], s.max[0], s.hold[0]), (-127,-73,-53,-50));
    assert_eq!((s.min[39], s.errors[0], s.errors[39]), (-128,0,255));
    let b = ble::BlePacket::decode(&frames[1]).unwrap();
    assert_eq!((b.frame_id, b.channel, b.rssi_dbm, b.data.len()), (1,38,-61,11));
    println!("SDCC -> s51 -> Rust Spectrum + BLE OK");
}
