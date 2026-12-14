fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "COM3".into());
    println!("Opening {}", port);
    let mut device = cc2540_spectrum::device::Device::open(&port)?;
    let frame = device.get_info()?;
    let p = &frame.payload;
    println!("Protocol: {}", p[0]);
    println!("Firmware: {}.{}.{}", p[1], p[2], p[3]);
    println!("Chip: CC{:04X}", u16::from_le_bytes([p[4], p[5]]));
    println!(
        "Frequency: {}-{} MHz",
        u16::from_le_bytes([p[6], p[7]]),
        u16::from_le_bytes([p[8], p[9]])
    );
    println!("Step: {} MHz", p[10]);
    println!("Points: {}", p[11]);
    println!("Max payload: {}", u16::from_le_bytes([p[12], p[13]]));
    println!("Capabilities: 0x{:04X}", u16::from_le_bytes([p[14], p[15]]));
    if p[0] != 1
        || !matches!(&p[1..4], [3, 0, 1] | [4, 0, 2])
        || u16::from_le_bytes([p[4], p[5]]) != 0x2540
        || u16::from_le_bytes([p[6], p[7]]) != 2402
        || u16::from_le_bytes([p[8], p[9]]) != 2480
        || p[10] != 2
        || p[11] != 40
        || u16::from_le_bytes([p[12], p[13]]) != 512
        || u16::from_le_bytes([p[14], p[15]]) & 3 != 3
    {
        return Err("Unexpected device configuration".into());
    }
    println!("RUST CC2540 GET_INFO TEST: PASS");
    let mut previous = None;
    for i in 0..3 {
        let f = device.get_status()?;
        let p = &f.payload;
        let count = u32::from_le_bytes(p[4..8].try_into()?);
        let errors = u32::from_le_bytes(p[12..16].try_into()?);
        println!(
            "STATUS {}: stage={} error={} RFSTAT=0x{:02X} scan_status={} sweeps={} sweep_us={} rf_errors={} valid_samples={}",
            i + 1,
            p[0],
            p[1],
            p[2],
            p[3],
            count,
            u32::from_le_bytes(p[8..12].try_into()?),
            errors,
            u32::from_le_bytes(p[16..20].try_into()?)
        );
        if p[0] != 6
            || p[1] != 0
            || p[2] != 0
            || p[3] != 0
            || errors != 0
            || previous.is_some_and(|v| v != count)
        {
            return Err("Unexpected idle status".into());
        }
        previous = Some(count);
        if i < 2 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    println!("RUST CC2540 GET_STATUS TEST: PASS");
    use std::time::{Duration, Instant};
    let ack = device.command(0x03, 0xf0)?;
    if ack.payload != [0x03, 0] {
        return Err("Invalid START ACK".into());
    }
    println!("START_SCAN ACK: PASS");
    let start = Instant::now();
    let mut previous_count = None;
    let mut first_drop = None;
    let mut strongest = (-128i16, 0u16);
    let mut min_time = u32::MAX;
    let mut max_time = 0u32;
    for i in 0..30 {
        let f = device.receive(Duration::from_secs(3))?;
        if f.kind != 0x90 || f.payload.len() != 216 {
            return Err("Invalid spectrum frame".into());
        }
        let p = &f.payload;
        let count = u32::from_le_bytes(p[0..4].try_into()?);
        let us = u32::from_le_bytes(p[4..8].try_into()?);
        let dropped = u32::from_le_bytes(p[8..12].try_into()?);
        let freq = u16::from_le_bytes(p[12..14].try_into()?);
        if freq != 2402 || p[14] != 2 || p[15] != 40 || f.seq != count as u16 {
            return Err("Invalid spectrum metadata".into());
        }
        if previous_count.is_some_and(|v: u32| count != v.wrapping_add(1)) {
            return Err("Spectrum sequence gap".into());
        }
        if first_drop.is_some_and(|v| v != dropped) {
            return Err("Dropped spectrum frame".into());
        }
        previous_count = Some(count);
        first_drop = Some(dropped);
        min_time = min_time.min(us);
        max_time = max_time.max(us);
        let mut peak = (-128i16, 0u16);
        for j in 0..40 {
            let a = p[16 + j] as i8 as i16;
            let b = p[56 + j] as i8 as i16;
            let c = p[96 + j] as i8 as i16;
            let h = p[136 + j] as i8 as i16;
            if [a, b, c, h].contains(&-128) || p[176 + j] != 0 || a > b || b > c || c > h {
                return Err(format!("Invalid RSSI or RF error at point {}", j).into());
            }
            if c > peak.0 {
                peak = (c, freq + 2 * j as u16);
            }
        }
        if peak.0 > strongest.0 {
            strongest = peak;
        }
        println!(
            "FRAME {:02}: sweep={} time_us={} dropped={} peak={} dBm at {} MHz",
            i + 1,
            count,
            us,
            dropped,
            peak.0,
            peak.1
        );
    }
    let elapsed = start.elapsed().as_secs_f64();
    let ack = device.command(0x04, 0xf0)?;
    if ack.payload != [0x04, 0] {
        return Err("Invalid STOP ACK".into());
    }
    println!("STOP_SCAN ACK: PASS");
    let f = device.get_status()?;
    let p = &f.payload;
    if p[0] != 6
        || p[1] != 0
        || p[2] != 0
        || p[3] != 0
        || u32::from_le_bytes(p[12..16].try_into()?) != 0
    {
        return Err("Unexpected final status".into());
    }
    println!("Final RFSTAT: 0x{:02X}", p[2]);
    println!("Final scan status: {}", p[3]);
    println!("Frames: 30");
    println!("Valid frequency points: 1200");
    println!("Elapsed: {:.3} s", elapsed);
    println!("FPS: {:.3}", 30.0 / elapsed);
    println!("Sweep time: {}-{} us", min_time, max_time);
    println!(
        "Strongest signal: {} dBm at {} MHz",
        strongest.0, strongest.1
    );
    println!("RUST CC2540 SPECTRUM STREAM TEST: PASS");
    Ok(())
}
