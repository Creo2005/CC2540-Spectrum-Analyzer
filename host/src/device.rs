use crate::protocol::{Frame, Parser, ble};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Device {
    port: Box<dyn serialport::SerialPort>,
    parser: Parser,
    pending: VecDeque<Frame>,
    ble_pending: VecDeque<Frame>,
    ble_pending_dropped: u64,
    seq: u16,
}
impl Device {
    pub fn open(name: &str) -> Result<Self> {
        let mut port = serialport::new(name, 115200)
            .timeout(Duration::from_millis(50))
            .open()?;
        port.write_data_terminal_ready(true)?;
        std::thread::sleep(Duration::from_millis(150));
        port.clear(serialport::ClearBuffer::Input)?;
        Ok(Self {
            port,
            parser: Parser::default(),
            pending: VecDeque::new(),
            ble_pending: VecDeque::new(),
            ble_pending_dropped: 0,
            seq: 0x1233,
        })
    }
    pub fn send(&mut self, kind: u8, payload: Vec<u8>) -> Result<u16> {
        self.seq = self.seq.wrapping_add(1);
        let frame = Frame {
            kind,
            seq: self.seq,
            payload,
        };
        self.port.write_all(&frame.encode()?)?;
        self.port.flush()?;
        Ok(self.seq)
    }
    pub fn receive(&mut self, timeout: Duration) -> Result<Frame> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 512];
        loop {
            if let Some(f) = self.pending.pop_front() {
                return Ok(f);
            }
            if Instant::now() >= deadline {
                return Err("Receive timeout".into());
            }
            match self.port.read(&mut buf) {
                Ok(n) => self.pending.extend(self.parser.feed(&buf[..n])),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    pub fn command(&mut self, kind: u8, expected: u8) -> Result<Frame> {
        let seq = self.send(kind, Vec::new())?;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Command timeout".into());
            }
            let f = self.receive(remaining)?;
            if f.kind == ble::PACKET {
                if self.ble_pending.len() >= 4096 {
                    self.ble_pending.pop_front();
                    self.ble_pending_dropped += 1;
                }
                self.ble_pending.push_back(f);
                continue;
            }
            if f.kind == 0x90 {
                continue;
            }
            if f.seq != seq {
                continue;
            }
            if f.kind == 0xf1 {
                return Err(format!("Device error: {:?}", f.payload).into());
            }
            if f.kind != expected {
                return Err("Unexpected response type".into());
            }
            return Ok(f);
        }
    }
    pub fn receive_ble(&mut self, timeout: Duration) -> Result<Frame> {
        if let Some(f) = self.ble_pending.pop_front() {
            return Ok(f);
        }
        self.receive(timeout)
    }
    pub fn ble_pending_count(&self) -> usize {
        self.ble_pending.len()
    }
    pub fn ble_pending_dropped(&self) -> u64 {
        self.ble_pending_dropped
    }
    pub fn transport_errors(&self) -> (u64, u64) {
        (self.parser.crc_errors, self.parser.header_errors)
    }
    pub fn supports_ble(&mut self) -> Result<bool> {
        let f = self.get_info()?;
        let capabilities = u16::from_le_bytes([f.payload[14], f.payload[15]]);
        Ok(capabilities & ble::CAPABILITY != 0)
    }
    fn ble_ack(&mut self, kind: u8) -> Result<()> {
        let f = self.command(kind, ble::ACK)?;
        if f.payload.as_slice() != [kind, 0] {
            return Err(format!("Invalid BLE ACK: {:?}", f.payload).into());
        }
        Ok(())
    }
    pub fn ble_start(&mut self) -> Result<()> {
        self.ble_ack(ble::START)
    }
    pub fn ble_stop(&mut self) -> Result<()> {
        self.ble_ack(ble::STOP)
    }
    fn ble_status_command(&mut self, command: u8, response: u8, length: usize) -> Result<Frame> {
        let f = self.command(command, response)?;
        if f.payload.len() != length {
            return Err(format!("Invalid BLE status length: {}", f.payload.len()).into());
        }
        Ok(f)
    }
    pub fn ble_get_status(&mut self) -> Result<Frame> {
        self.ble_status_command(ble::GET_STATUS, ble::STATUS, ble::STATUS_LEN)
    }
    pub fn ble_get_isr_status(&mut self) -> Result<Frame> {
        self.ble_status_command(ble::GET_ISR_STATUS, ble::ISR_STATUS, ble::ISR_STATUS_LEN)
    }
    pub fn ble_get_channel_status(&mut self) -> Result<Frame> {
        self.ble_status_command(ble::GET_CHANNEL_STATUS, ble::CHANNEL_STATUS, ble::CHANNEL_STATUS_LEN)
    }

    pub fn get_info(&mut self) -> Result<Frame> {
        let f = self.command(0x01, 0x81)?;
        if f.payload.len() != 16 {
            return Err("Invalid INFO length".into());
        }
        Ok(f)
    }
    pub fn get_status(&mut self) -> Result<Frame> {
        let f = self.command(0x02, 0x82)?;
        if f.payload.len() != 20 {
            return Err("Invalid STATUS length".into());
        }
        Ok(f)
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.port.write_data_terminal_ready(false);
    }
}
pub fn get_info(name: &str) -> Result<Frame> {
    Device::open(name)?.get_info()
}
