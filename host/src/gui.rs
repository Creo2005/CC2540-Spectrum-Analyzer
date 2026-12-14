mod ble_export_gui;
mod ble_gui;
mod ble_history_gui;
use cc2540_spectrum::{
    device::Device,
    spectrum::{POINTS, Spectrum},
};
use eframe::egui;
use cc2540_spectrum::ble_worker::{BleWorkerState,SharedBleState,run_ble_worker};
use egui_plot::{Legend, Line, Plot, PlotImage, PlotPoint, PlotPoints, Polygon, Text};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
const HISTORY: usize = 512;
const HISTORY_CAPACITY: usize = 20000;
const DURATIONS: [u32; 7] = [15, 30, 64, 120, 300, 600, 1800];
fn duration_label(s: u32) -> String {
    if s < 120 {
        format!("{} s", s)
    } else {
        format!("{} min", s / 60)
    }
}
fn waterfall_color(v: i8, lo: i32, hi: i32) -> egui::Color32 {
    if v == -128 {
        return egui::Color32::BLACK;
    }
    let t = ((v as f32 - lo as f32) / (hi - lo).max(1) as f32).clamp(0.0, 1.0);
    let palette = [
        [8u8, 12, 35],
        [20, 55, 135],
        [15, 150, 205],
        [45, 220, 130],
        [255, 180, 30],
        [255, 245, 180],
    ];
    let x = t * 5.0;
    let i = (x as usize).min(4);
    let a = x - i as f32;
    let rgb = std::array::from_fn::<u8, 3, _>(|j| {
        (palette[i][j] as f32 * (1.0 - a) + palette[i + 1][j] as f32 * a) as u8
    });
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
#[derive(Clone)]
struct HistoryRow {
    at: Instant,
    values: [[i8; POINTS]; 3],
}
impl HistoryRow {
    fn from_spectrum(s: &Spectrum) -> Self {
        Self {
            at: Instant::now(),
            values: std::array::from_fn(|k| {
                std::array::from_fn(|i| {
                    if s.valid(i) {
                        [s.min[i], s.avg[i], s.max[i]][k]
                    } else {
                        -128
                    }
                })
            }),
        }
    }
}
struct LiveState {
    history: std::collections::VecDeque<HistoryRow>,
    latest: Option<Spectrum>,
    status: String,
    fps: f64,
    frames: u64,
}
impl Default for LiveState {
    fn default() -> Self {
        Self {
            latest: None,
            history: std::collections::VecDeque::with_capacity(HISTORY),
            status: "Idle".into(),
            fps: 0.0,
            frames: 0,
        }
    }
}
fn status(shared: &Arc<Mutex<LiveState>>, message: String) {
    shared.lock().unwrap().status = message;
}
fn worker(
    port: String,
    shared: Arc<Mutex<LiveState>>,
    stop: Arc<AtomicBool>,
    reset: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut device = Device::open(&port)?;
    let info = device.get_info()?;
    if info.payload[4..6] != [0x40, 0x25] || info.payload[10] != 2 || info.payload[11] != 40 || u16::from_le_bytes([info.payload[14],info.payload[15]]) & 1 == 0 {
        return Err("Unsupported device configuration".into());
    }
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let ack = device.command(0x03, 0xf0)?;
    if ack.payload != [3, 0] {
        return Err("Invalid START ACK".into());
    }
    println!("START_SCAN ACK: PASS");
    status(&shared, format!("Scanning - {}", port));
    let mut timer = Instant::now();
    let mut frames = 0u32;
    while !stop.load(Ordering::Relaxed) {
        if reset.swap(false, Ordering::Relaxed) {
            let ack = device.command(0x06, 0xf0)?;
            if ack.payload != [6, 0] {
                return Err("Invalid RESET HOLD ACK".into());
            }
            println!("RESET_HOLD ACK: PASS");
            let frame = device.receive(Duration::from_secs(2))?;
            let spectrum = Spectrum::decode(&frame)?;
            let valid = spectrum.valid_points();
            let matched = (0..POINTS)
                .filter(|&i| spectrum.valid(i) && spectrum.max[i] == spectrum.hold[i])
                .count();
            println!(
                "RESET_HOLD first frame: sweep={} valid={}/40 max_equals_hold={}/40",
                spectrum.count, valid, matched
            );
            let mut s = shared.lock().unwrap();
            let row = HistoryRow::from_spectrum(&spectrum);
            if s.history.len() >= HISTORY_CAPACITY {
                s.history.pop_back();
            }
            s.history.push_front(row);
            s.latest = Some(spectrum);
            s.frames += 1;
            frames += 1;
        }
        let frame = device.receive(Duration::from_secs(1))?;
        if frame.kind != 0x90 {
            continue;
        }
        let spectrum = Spectrum::decode(&frame)?;
        frames += 1;
        let mut s = shared.lock().unwrap();
        s.frames += 1;
        let row = HistoryRow::from_spectrum(&spectrum);
        if s.history.len() >= HISTORY_CAPACITY {
            s.history.pop_back();
        }
        s.history.push_front(row);
        s.latest = Some(spectrum);
        let elapsed = timer.elapsed().as_secs_f64();
        if elapsed >= 1.0 {
            s.fps = frames as f64 / elapsed;
            frames = 0;
            timer = Instant::now();
        }
    }
    let ack = device.command(0x04, 0xf0)?;
    if ack.payload != [4, 0] {
        return Err("Invalid STOP ACK".into());
    }
    println!("STOP_SCAN ACK: PASS");
    let f = device.get_status()?;
    println!(
        "Final RFSTAT: 0x{:02X}; scan status: {}",
        f.payload[2], f.payload[3]
    );
    status(&shared, "Stopped".into());
    Ok(())
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct AppSettings {
    port: String,
    visible: [bool; 4],
    waterfall: bool,
    wf_low: i32,
    wf_high: i32,
    wf_ratio: f32,
    wf_source: usize,
    wf_duration: u32,
    show_wifi: bool,
    show_zigbee: bool,
    show_ble: bool,
}
impl Default for AppSettings {
    fn default() -> Self {
        Self::capture(&SpectrumApp::default())
    }
}
impl AppSettings {
    fn capture(app: &SpectrumApp) -> Self {
        Self {
            port: app.port.clone(),
            visible: app.visible.clone(),
            waterfall: app.waterfall.clone(),
            wf_low: app.wf_low.clone(),
            wf_high: app.wf_high.clone(),
            wf_ratio: app.wf_ratio.clone(),
            wf_source: app.wf_source,
            wf_duration: app.wf_duration,
            show_wifi: app.show_wifi.clone(),
            show_zigbee: app.show_zigbee.clone(),
            show_ble: app.show_ble.clone(),
        }
    }
    fn apply(self, app: &mut SpectrumApp) {
        app.port = self.port;
        app.visible = self.visible;
        app.waterfall = self.waterfall;
        app.wf_low = self.wf_low;
        app.wf_high = self.wf_high;
        app.wf_ratio = self.wf_ratio;
        app.wf_source = self.wf_source;
        app.wf_duration = if DURATIONS.contains(&self.wf_duration) {
            self.wf_duration
        } else {
            64
        };
        app.show_wifi = self.show_wifi;
        app.show_zigbee = self.show_zigbee;
        app.show_ble = self.show_ble;
        app.wf_low = app.wf_low.clamp(-130, -70);
        app.wf_high = app.wf_high.clamp(-60, 0);
        app.wf_ratio = if app.wf_ratio.is_finite() {
            app.wf_ratio.clamp(0.2, 0.65)
        } else {
            0.42
        };
        app.wf_source = app.wf_source.min(2);
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
enum AppMode {
    #[default]
    Spectrum,
    Ble,
    PacketHistory,
    Diagnostics,
}

struct SpectrumApp {
    mode: AppMode,
    ble_shared: SharedBleState,
    ble_view: ble_gui::BleGuiState,
    png_mode: usize,
    png_requested: bool,
    export_busy: bool,
    export_rx: Option<std::sync::mpsc::Receiver<String>>,
    export_status: String,
    ports: Vec<serialport::SerialPortInfo>,
    port_refresh: Option<Instant>,
    port_error: Option<String>,
    port: String,
    shared: Arc<Mutex<LiveState>>,
    stop: Arc<AtomicBool>,
    reset: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    visible: [bool; 4],
    waterfall: bool,
    wf_low: i32,
    wf_high: i32,
    wf_ratio: f32,
    wf_source: usize,
    wf_duration: u32,
    show_wifi: bool,
    show_zigbee: bool,
    show_ble: bool,
    first_view: bool,
    wf_texture: Option<egui::TextureHandle>,
    wf_cache_key: Option<(Option<Instant>, usize, usize, i32, i32, u32)>,
    wf_bins: Vec<[i8; POINTS]>,
}
impl Default for SpectrumApp {
    fn default() -> Self {
        Self {
            mode: AppMode::Spectrum,
            ble_shared: Arc::new(Mutex::new(BleWorkerState::default())),
            ble_view: ble_gui::BleGuiState::default(),
            port: "COM3".into(),
            ports: Vec::new(),
            port_refresh: None,
            port_error: None,
            shared: Arc::new(Mutex::new(LiveState::default())),
            stop: Arc::new(AtomicBool::new(false)),
            reset: Arc::new(AtomicBool::new(false)),
            handle: None,
            visible: [true; 4],
            waterfall: true,
            wf_low: -110,
            wf_high: -30,
            wf_ratio: 0.42,
            wf_source: 2,
            wf_duration: 64,
            show_wifi: false,
            show_zigbee: false,
            show_ble: false,
            first_view: true,
            wf_texture: None,
            wf_cache_key: None,
            png_mode: 2,
            png_requested: false,
            export_busy: false,
            export_rx: None,
            export_status: String::new(),
            wf_bins: vec![[-128; POINTS]; HISTORY],
        }
    }
}
impl SpectrumApp {
    fn reset_layout(&mut self, ctx: &egui::Context) {
        let mut settings = AppSettings::default();
        settings.port = self.port.clone();
        settings.apply(self);
        self.png_mode = 2;
        self.png_requested = false;
        self.wf_cache_key = None;
        self.first_view = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1200.0, 760.0)));
        ctx.request_repaint();
    }
    fn export_png(&mut self, ctx: egui::Context, rect: egui::Rect) {
        if self.export_busy {
            return;
        }
        let scale = ctx.pixels_per_point();
        let mode = self.png_mode;
        let (tx, rx) = std::sync::mpsc::channel();
        self.export_rx = Some(rx);
        self.export_busy = true;
        self.export_status = "Capturing PNG...".into();
        let repaint = ctx.clone();
        ctx.request_screenshot(move |shot| {
            thread::spawn(move || {
                let result = (|| -> Result<String, Box<dyn std::error::Error>> {
                    let x0 = ((rect.min.x * scale).floor().max(0.0) as usize).min(shot.width());
                    let y0 = ((rect.min.y * scale).floor().max(0.0) as usize).min(shot.height());
                    let x1 = ((rect.max.x * scale).ceil().max(0.0) as usize).min(shot.width());
                    let y1 = ((rect.max.y * scale).ceil().max(0.0) as usize).min(shot.height());
                    if x1 <= x0 || y1 <= y0 {
                        return Err("Invalid capture area".into());
                    }
                    let crop = shot.region_by_pixels([x0, y0], [x1 - x0, y1 - y0]);
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    let name = format!(
                        "CC2540_{}_{}.png",
                        ["Spectrum", "Waterfall", "Combined"][mode],
                        stamp
                    );
                    let Some(path) = rfd::FileDialog::new()
                        .add_filter("PNG image", &["png"])
                        .set_file_name(&name)
                        .save_file()
                    else {
                        return Ok("PNG export cancelled".into());
                    };
                    let rgb: Vec<u8> = crop
                        .pixels()
                        .iter()
                        .flat_map(|c| [c.r(), c.g(), c.b()])
                        .collect();
                    image::save_buffer_with_format(
                        &path,
                        &rgb,
                        crop.width() as u32,
                        crop.height() as u32,
                        image::ColorType::Rgb8,
                        image::ImageFormat::Png,
                    )?;
                    Ok(format!(
                        "PNG saved: {} x {} | {}",
                        crop.width(),
                        crop.height(),
                        path.display()
                    ))
                })();
                let message = result.unwrap_or_else(|e| format!("PNG export failed: {}", e));
                println!("{}", message);
                let _ = tx.send(message);
                repaint.request_repaint();
            });
        });
    }
    fn export_csv(&mut self, history_mode: bool, ctx: egui::Context) {
        if self.export_busy {
            return;
        }
        let (latest, history) = {
            let state = self.shared.lock().unwrap();
            (
                state.latest.clone(),
                if history_mode {
                    state.history.clone()
                } else {
                    std::collections::VecDeque::new()
                },
            )
        };
        if (history_mode && history.is_empty()) || (!history_mode && latest.is_none()) {
            self.export_status = "No measurements to export".into();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.export_rx = Some(rx);
        self.export_busy = true;
        self.export_status = "Export in progress...".into();
        thread::spawn(move || {
            let result = (|| -> std::io::Result<String> {
                use std::io::{BufWriter, Write};
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let name = format!(
                    "CC2540_{}_{}.csv",
                    if history_mode { "History" } else { "Spectrum" },
                    stamp
                );
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name(&name)
                    .save_file()
                else {
                    return Ok("Export cancelled".into());
                };
                let mut out = BufWriter::new(std::fs::File::create(&path)?);
                out.write_all(&[0xEF, 0xBB, 0xBF])?;
                let mut rows = 0usize;
                if history_mode {
                    writeln!(out, "Time_s,Frequency_MHz,MIN_dBm,AVG_dBm,MAX_dBm,Valid")?;
                    let origin = history.back().unwrap().at;
                    for row in history.iter().rev() {
                        let t = row.at.duration_since(origin).as_secs_f64();
                        for i in 0..POINTS {
                            let v = [row.values[0][i], row.values[1][i], row.values[2][i]];
                            let valid = !v.contains(&-128);
                            if valid {
                                writeln!(
                                    out,
                                    "{:.3},{},{},{},{},1",
                                    t,
                                    2402 + 2 * i,
                                    v[0],
                                    v[1],
                                    v[2]
                                )?;
                            } else {
                                writeln!(out, "{:.3},{},,,,0", t, 2402 + 2 * i)?;
                            }
                            rows += 1;
                        }
                    }
                } else if let Some(s) = latest {
                    writeln!(
                        out,
                        "Sweep,Frequency_MHz,MIN_dBm,AVG_dBm,MAX_dBm,HOLD_dBm,Error,Valid,Sweep_us,Dropped"
                    )?;
                    for i in 0..POINTS {
                        let f = s.frequency(i).unwrap();
                        if s.valid(i) {
                            writeln!(
                                out,
                                "{},{},{},{},{},{},{},1,{},{}",
                                s.count,
                                f,
                                s.min[i],
                                s.avg[i],
                                s.max[i],
                                s.hold[i],
                                s.errors[i],
                                s.sweep_us,
                                s.dropped
                            )?;
                        } else {
                            writeln!(
                                out,
                                "{},{},,,,,{},0,{},{}",
                                s.count, f, s.errors[i], s.sweep_us, s.dropped
                            )?;
                        }
                        rows += 1;
                    }
                }
                out.flush()?;
                Ok(format!("CSV saved: {} rows | {}", rows, path.display()))
            })();
            let message = result.unwrap_or_else(|e| format!("CSV export failed: {}", e));
            println!("{}", message);
            let _ = tx.send(message);
            ctx.request_repaint();
        });
    }
    fn is_analyzer(p: &serialport::SerialPortInfo) -> bool {
        matches!(&p.port_type,serialport::SerialPortType::UsbPort(u) if u.vid==0x1FFB && u.pid==0x2200)
    }
    fn port_label(p: &serialport::SerialPortInfo) -> String {
        match &p.port_type {
            serialport::SerialPortType::UsbPort(u) => format!(
                "{} - {} [{:04X}:{:04X}]",
                p.port_name,
                if Self::is_analyzer(p) {
                    "CC2540 candidate"
                } else {
                    u.product.as_deref().unwrap_or("USB Serial")
                },
                u.vid,
                u.pid
            ),
            _ => p.port_name.clone(),
        }
    }
    fn refresh_ports(&mut self) {
        self.port_refresh = Some(Instant::now());
        match serialport::available_ports() {
            Ok(mut ports) => {
                ports.sort_by(|a, b| {
                    Self::is_analyzer(b)
                        .cmp(&Self::is_analyzer(a))
                        .then_with(|| a.port_name.cmp(&b.port_name))
                });
                self.port_error = None;
                if !ports.iter().any(|p| p.port_name == self.port) {
                    let mut candidates = ports.iter().filter(|p| Self::is_analyzer(p));
                    if let Some(p) = candidates.next() {
                        if candidates.next().is_none() {
                            self.port = p.port_name.clone();
                        }
                    }
                }
                self.ports = ports;
            }
            Err(e) => {
                self.port_error = Some(e.to_string());
                self.ports.clear();
            }
        }
    }
    fn show_ble_mode(&mut self,ui:&mut egui::Ui,running:bool) {
        ui.horizontal(|ui| {
            ui.label("Port:");
            ui.add_enabled_ui(!running,|ui| {
                egui::ComboBox::from_id_salt("ble_serial_port").selected_text(&self.port).show_ui(ui,|ui| {
                    for p in &self.ports {ui.selectable_value(&mut self.port,p.port_name.clone(),Self::port_label(p));}
                });
                if ui.button("REFRESH").clicked(){self.refresh_ports();}
            });
            if matches!(self.mode,AppMode::Ble|AppMode::PacketHistory) && ui.add_enabled(!running && self.ports.iter().any(|p|p.port_name==self.port),egui::Button::new("START")).clicked(){ble_history_gui::reset_session(ui); self.start_ble();}
            if ui.add_enabled(running,egui::Button::new("STOP")).clicked(){self.stop();}
        });
        let s=self.ble_shared.lock().unwrap();
        ui.label(&s.message);
        ui.label(format!("Packets: {} | Rate: {:.2} pkt/s | Addresses: {}",s.packets,s.packets_per_second,s.database.len()));
        ui.label(format!("Buffer: {} / {}",s.packet_buffer.len(),cc2540_spectrum::ble_worker::BLE_PACKET_BUFFER_CAPACITY));
        let mut export_job:Option<Box<dyn FnOnce()->Result<Option<String>,String>+Send>>=None;
        ui.horizontal_wrapped(|ui| {
            let scope_id=egui::Id::unique(if self.mode==AppMode::Ble{"device_export_filtered"}else{"packet_export_filtered"});
            let mut filtered=ui.data_mut(|d|d.get_temp::<bool>(scope_id).unwrap_or(false));
            if matches!(self.mode,AppMode::Ble|AppMode::PacketHistory){
                ui.label("Export scope:");
                ui.selectable_value(&mut filtered,false,"All");
                ui.selectable_value(&mut filtered,true,"Filtered");
                ui.data_mut(|d|d.insert_temp(scope_id,filtered));
            }
            if self.mode==AppMode::Ble {
                let now=Instant::now();
                let timeout=s.database.limits().active_timeout;
                let count=s.database.devices.values().filter(|d|!filtered||self.ble_view.filter.matches(d,now,timeout)).count();
                ui.label(format!("{} devices",count));
                if ui.add_enabled(!self.export_busy && count>0,egui::Button::new("Export Devices CSV")).clicked(){
                    let mut database=s.database.clone();
                    if filtered{database.devices.retain(|_,d|self.ble_view.filter.matches(d,now,timeout));}
                    export_job=Some(Box::new(move||ble_export_gui::export_devices_csv(&database,now)));
                }
            }
            if self.mode==AppMode::PacketHistory {
                let (count,_)=ble_history_gui::export_records(ui,&s,filtered,false);
                ui.label(format!("{} packets",count));
                if ui.add_enabled(!self.export_busy && count>0,egui::Button::new("Export PCAP")).clicked(){
                    let (_,records)=ble_history_gui::export_records(ui,&s,filtered,true);
                    export_job=Some(Box::new(move||ble_export_gui::export_pcap(&records)));
                }
                if ui.add_enabled(!self.export_busy && count>0,egui::Button::new("Export Packets CSV")).clicked(){
                    let (_,records)=ble_history_gui::export_records(ui,&s,filtered,true);
                    export_job=Some(Box::new(move||ble_export_gui::export_packets_csv(&records)));
                }
            }
            ui.label(&self.export_status);
        });
        if self.mode==AppMode::Ble {ble_gui::show_device_table(ui,&s,&mut self.ble_view);}
        if self.mode==AppMode::PacketHistory {ble_history_gui::show_packet_history(ui,&s);} if self.mode==AppMode::Diagnostics {
            ui.label(format!("USB CRC: {} | Header errors: {} | Sequence gaps: {}",s.usb_crc_errors,s.usb_header_errors,s.sequence_gaps));
            ui.label(format!("Host drops: {} | Device drops: {}",s.host_queue_dropped,s.device_queue_dropped));
            ble_gui::show_diagnostics(ui,&s);
        }
        drop(s);
        if let Some(job)=export_job {
            let (tx,rx)=std::sync::mpsc::channel();
            self.export_rx=Some(rx);
            self.export_busy=true;
            self.export_status="BLE export in progress...".into();
            let ctx=ui.ctx().clone();
            thread::spawn(move|| {
                let message=match job(){Ok(Some(message))=>message,Ok(None)=>"Export cancelled".into(),Err(e)=>format!("BLE export failed: {}",e)};
                println!("{}",message);
                let _=tx.send(message);
                ctx.request_repaint();
            });
        }
    }
    fn start_ble(&mut self) {
        if self.handle.is_some() {return;}
        self.stop=Arc::new(AtomicBool::new(false));
        let port=self.port.clone();
        let shared=self.ble_shared.clone();
        let stop=self.stop.clone();
        self.handle=Some(thread::spawn(move||run_ble_worker(port,shared,stop)));
    }
    fn start(&mut self) {
        if self.handle.is_some() {return;}
        self.stop = Arc::new(AtomicBool::new(false));
        *self.shared.lock().unwrap() = LiveState {
            status: "Connecting...".into(),
            ..Default::default()
        };
        let port = self.port.clone();
        let shared = self.shared.clone();
        let stop = self.stop.clone();
        self.reset.store(false, Ordering::Relaxed);
        let reset = self.reset.clone();
        self.handle = Some(thread::spawn(move || {
            if let Err(e) = worker(port, shared.clone(), stop, reset) {
                println!("Worker error: {}", e);
                status(&shared, format!("Error: {}", e));
            }
        }));
    }
    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Drop for SpectrumApp {
    fn drop(&mut self) {
        self.stop();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
impl eframe::App for SpectrumApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "cc2540_known_devices_v1", &self.ble_view.filter.known);
        eframe::set_value(storage, "cc2540_settings_v1", &AppSettings::capture(self));
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.handle.as_ref().is_some_and(|h| h.is_finished()) {
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
        if let Some(rx) = &self.export_rx {
            match rx.try_recv() {
                Ok(message) => {
                    self.export_status = message;
                    self.export_busy = false;
                    self.export_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.export_status = "Export worker disconnected".into();
                    self.export_busy = false;
                    self.export_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let running = self.handle.is_some();
        if !running
            && self
                .port_refresh
                .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(2))
        {
            self.refresh_ports();
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(2));
        let mut fit_view = self.first_view;
        self.first_view = false;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("CC2540 Spectrum Analyzer / BLE Scanner");
            ui.horizontal(|ui| {
                let spectrum_allowed=!running || self.mode==AppMode::Spectrum;
                let ble_allowed=!running || self.mode!=AppMode::Spectrum;
                ui.add_enabled_ui(spectrum_allowed,|ui| {
                    ui.selectable_value(&mut self.mode,AppMode::Spectrum,"Spectrum Analyzer");
                });
                ui.add_enabled_ui(ble_allowed,|ui| {
                    ui.selectable_value(&mut self.mode,AppMode::Ble,"BLE Scanner");
                    ui.selectable_value(&mut self.mode,AppMode::PacketHistory,"Packet History"); ui.selectable_value(&mut self.mode,AppMode::Diagnostics,"Diagnostics");
                });
            });
            ui.separator();
            if self.mode!=AppMode::Spectrum {
                self.show_ble_mode(ui,running);
                return;
            }
            ui.horizontal(|ui| {
                ui.label("Port:");
                ui.add_enabled_ui(!running,|ui|{let selected=self.ports.iter().find(|p|p.port_name==self.port).map(Self::port_label).unwrap_or_else(||format!("{} (not connected)",self.port));egui::ComboBox::from_id_salt("serial_port_selector").selected_text(selected).width(220.0).show_ui(ui,|ui|{for p in &self.ports{ui.selectable_value(&mut self.port,p.port_name.clone(),Self::port_label(p));}if self.ports.is_empty(){ui.label("No serial ports found");}});if ui.button("REFRESH").clicked(){self.refresh_ports();}if let Some(e)=&self.port_error{ui.colored_label(egui::Color32::RED,"Port enumeration failed").on_hover_text(e);}});
                if ui
                    .add_enabled(!running && self.ports.iter().any(|p|p.port_name==self.port), egui::Button::new("START"))
                    .clicked()
                {
                    self.start();
                }
                if ui.add_enabled(running, egui::Button::new("STOP")).clicked() {
                    self.stop();
                }
                ui.separator();
                if ui
                    .add_enabled(running, egui::Button::new("RESET HOLD"))
                    .clicked()
                {
                    self.reset.store(true, Ordering::Relaxed);
                }
                ui.separator();
                fit_view |= ui.button("FIT VIEW").clicked();if ui.add_enabled(!self.export_busy,egui::Button::new("RESET LAYOUT")).on_hover_text("Restore default interface settings without clearing measurements").clicked(){self.reset_layout(ui.ctx());fit_view=true;}
                ui.separator();
                ui.label("2402 - 2480 MHz | Step: 2 MHz | 40 points");
            });
            ui.horizontal_wrapped(|ui|{let(has_spectrum,has_history)={let state=self.shared.lock().unwrap();(state.latest.is_some(),!state.history.is_empty())};if ui.add_enabled(!self.export_busy&&has_spectrum,egui::Button::new("EXPORT SPECTRUM")).clicked(){self.export_csv(false,ui.ctx().clone());}if ui.add_enabled(!self.export_busy&&has_history,egui::Button::new("EXPORT HISTORY")).clicked(){self.export_csv(true,ui.ctx().clone());}ui.separator();egui::ComboBox::from_id_salt("png_mode").selected_text(["Spectrum","Waterfall","Spectrum + Waterfall"][self.png_mode]).show_ui(ui,|ui|{ui.selectable_value(&mut self.png_mode,0,"Spectrum");ui.selectable_value(&mut self.png_mode,1,"Waterfall");ui.selectable_value(&mut self.png_mode,2,"Spectrum + Waterfall");});if ui.add_enabled(!self.export_busy&&has_spectrum&&(self.png_mode==0||(self.waterfall&&has_history)),egui::Button::new("SAVE PNG")).clicked(){self.png_requested=true;}ui.label(&self.export_status);});let names = ["MIN", "AVG", "MAX", "MAX HOLD"];
            let colors = [
                egui::Color32::from_rgb(87, 152, 237),
                egui::Color32::from_rgb(70, 213, 213),
                egui::Color32::LIGHT_GREEN,
                egui::Color32::from_rgb(239, 173, 66),
            ];
            ui.horizontal(|ui| {
                ui.separator();ui.checkbox(&mut self.show_wifi,egui::RichText::new("Wi-Fi").color(egui::Color32::from_rgb(65,145,235)));ui.checkbox(&mut self.show_zigbee,egui::RichText::new("Zigbee").color(egui::Color32::from_rgb(45,190,115)));ui.checkbox(&mut self.show_ble,egui::RichText::new("BLE").color(egui::Color32::from_rgb(170,120,245)));for i in 0..4 {
                    ui.checkbox(
                        &mut self.visible[i],
                        egui::RichText::new(names[i]).color(colors[i]),
                    );
                }
            });
            let (latest, message, fps, frames) = {
                let s = self.shared.lock().unwrap();
                (s.latest.clone(), s.status.clone(), s.fps, s.frames)
            };
            ui.label(message);
            ui.horizontal(|ui| {
                ui.label(format!("FPS: {:.2}", fps));
                ui.separator();
                ui.label(format!("Frames: {}", frames));
                if let Some(s) = &latest {
                    ui.separator();
                    ui.label(format!("Sweep: {}", s.count));
                    ui.separator();
                    ui.label(format!("Valid: {}/40", s.valid_points()));
                    if let Some((f, r)) = s.peak() {
                        ui.separator();
                        ui.label(format!("Peak: {} dBm @ {} MHz", r, f));
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.waterfall, "Waterfall");
                if self.waterfall {
                    egui::ComboBox::from_id_salt("history_duration").selected_text(duration_label(self.wf_duration)).show_ui(ui,|ui|{for seconds in DURATIONS{ui.selectable_value(&mut self.wf_duration,seconds,duration_label(seconds));}}); egui::ComboBox::from_label("Source")
                        .selected_text(["MIN", "AVG", "MAX"][self.wf_source])
                        .show_ui(ui, |ui| {
                            for (k, name) in ["MIN", "AVG", "MAX"].iter().enumerate() {
                                ui.selectable_value(&mut self.wf_source, k, *name);
                            }
                        });
                }
                if self.waterfall {
                    ui.separator(); ui.label("Low RSSI:"); ui.add(egui::Slider::new(&mut self.wf_low,-130..=-70).suffix(" dBm"));
                    ui.separator(); ui.label("High RSSI:"); ui.add(egui::Slider::new(&mut self.wf_high,-60..=0).suffix(" dBm"));
                    ui.separator(); ui.label("Waterfall height:"); let mut percent = (self.wf_ratio * 100.0).round() as i32;
                    if ui
                        .add(
                            egui::Slider::new(&mut percent, 20..=65)
                                .suffix("%")
                                ,
                        )
                        .changed()
                    {
                        self.wf_ratio = percent as f32 / 100.0;
                    }
                    if ui.button("CLEAR WATERFALL").clicked() {
                        self.shared.lock().unwrap().history.clear();
                    }
                }
            });
            let mut spectrum_cursor=String::from("Move cursor over spectrum"); let (spectrum_rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),22.0),egui::Sense::hover()); let wf_height = if self.waterfall {
                (ui.available_height() * self.wf_ratio).max(80.0)
            } else {
                0.0
            };

            let plot_height = if self.waterfall {
                (ui.available_height() - wf_height - 110.0).max(100.0)
            } else {
                ui.available_height().max(100.0)
            };
            let spectrum_top=ui.cursor().min.y; Plot::new("live_spectrum")
                .allow_zoom([false, true])
                .allow_scroll(false)
                .y_axis_min_width(64.0)
                .link_axis(egui::Id::unique("frequency_axis"), [true, false])
                .link_cursor(egui::Id::unique("frequency_cursor"), [true, false])
                .height(plot_height)
                .legend(Legend::default())
                .include_x(2402.0)
                .include_x(2480.0)
                .include_y(-110.0)
                .include_y(-20.0)
                .x_axis_label("Frequency (MHz)")
                .y_axis_label("RSSI (dBm)")
                .show(ui, |plot_ui| {
let mut channels:Vec<(f64,f64,f64,f64,egui::Color32,String)>=Vec::new();if self.show_wifi{for ch in 1..=13{let f=2412.0+5.0*(ch-1) as f64;let y=-24.0-6.0*((ch-1)%3) as f64;channels.push((f,10.0,y-5.0,y,egui::Color32::from_rgb(65,145,235),format!("W{}",ch)));}}if self.show_zigbee{for ch in 11..=26{let f=2405.0+5.0*(ch-11) as f64;let c=if ch==25{egui::Color32::from_rgb(255,170,40)}else{egui::Color32::from_rgb(45,190,115)};channels.push((f,1.0,-53.0,-44.0,c,format!("Z{}",ch)));}}if self.show_ble{for (ch,f) in [(37,2402.0),(38,2426.0),(39,2480.0)]{channels.push((f,1.0,-65.0,-56.0,egui::Color32::from_rgb(170,120,245),format!("B{}",ch)));}}for (f,w,y0,y1,c,label) in channels{let left=(f-w).max(2401.0);let right=(f+w).min(2481.0);let points=vec![[left,y0],[right,y0],[right,y1],[left,y1]];plot_ui.polygon(Polygon::new("",points).stroke(egui::Stroke::new(0.8,c)).fill_color(egui::Color32::from_rgba_unmultiplied(c.r(),c.g(),c.b(),28)).allow_hover(false));plot_ui.text(Text::new("",PlotPoint::new(f,(y0+y1)/2.0),egui::RichText::new(label).size(10.0)).color(c).allow_hover(false));}

                    if fit_view || plot_ui.response().double_clicked() { plot_ui.set_auto_bounds([false,false]);
                        plot_ui.set_plot_bounds_x(2401.0..=2481.0);
                        plot_ui.set_plot_bounds_y(-110.0..=-20.0);
                    }
                    if plot_ui.response().contains_pointer() {
                        let delta = plot_ui.ctx().input(|i| {
                            if i.modifiers.ctrl {
                                0.0
                            } else {
                                i.smooth_scroll_delta.y
                            }
                        });
                        if delta.abs() > 0.01 {
                            let factor = (delta * 0.005).exp().clamp(0.5, 2.0);
                            plot_ui.zoom_bounds_around_hovered(egui::vec2(factor, 1.0));
                        }
                    }
                    if let Some(s) = &latest {
                        if plot_ui.response().contains_pointer(){if let Some(pos)=plot_ui.pointer_coordinate(){let start=s.start_mhz as f64;let step=s.step_mhz as f64;let index=((pos.x-start)/step).round() as isize;if index>=0 && index<(POINTS as isize) && pos.x>=start-step/2.0 && pos.x<start+step*(POINTS as f64-0.5){let i=index as usize;let freq=s.frequency(i).unwrap();spectrum_cursor=if s.valid(i){format!("{} MHz | MIN: {} dBm | AVG: {} dBm | MAX: {} dBm | MAX HOLD: {} dBm",freq,s.min[i],s.avg[i],s.max[i],s.hold[i])}else{format!("{} MHz | Invalid RSSI",freq)};}}} let arrays = [&s.min, &s.avg, &s.max, &s.hold];
                        for k in 0..4 {
                            if self.visible[k] {
                                let points: PlotPoints = (0..POINTS)
                                    .map(|i| {
                                        [
                                            s.frequency(i).unwrap() as f64,
                                            if s.valid(i) {
                                                arrays[k][i] as f64
                                            } else {
                                                f64::NAN
                                            },
                                        ]
                                    })
                                    .collect();
                                plot_ui
                                    .line(Line::new(names[k], points).color(colors[k]).width(1.5));
                            }
                        }
                    }
                });
            let spectrum_area=egui::Rect::from_min_max(egui::pos2(ui.max_rect().min.x,spectrum_top),egui::pos2(ui.max_rect().max.x,ui.cursor().min.y));let mut waterfall_area:Option<egui::Rect>=None;ui.painter().text(spectrum_rect.left_center(),egui::Align2::LEFT_CENTER,spectrum_cursor,egui::FontId::proportional(14.0),ui.visuals().text_color());
            if self.waterfall {
                let waterfall_top=ui.cursor().min.y;let span=self.wf_duration as f64;let bin_seconds=span/HISTORY as f64;let (history_seconds,history_count,cache_key,rebuild)={let state=self.shared.lock().unwrap();let history=&state.history;let seconds=match(history.front(),history.back()){(Some(a),Some(b))=>a.at.duration_since(b.at).as_secs_f64(),_=>0.0};let key=(history.front().map(|r|r.at),history.len(),self.wf_source,self.wf_low,self.wf_high,self.wf_duration);let rebuild=self.wf_cache_key!=Some(key)||self.wf_texture.is_none();if rebuild{self.wf_bins.fill([-128;POINTS]);if let Some(newest)=history.front(){let mut newer_age:Option<f64>=None;for row in history{let age=newest.at.duration_since(row.at).as_secs_f64();let y=(age/bin_seconds).floor() as usize;let first=if bin_seconds<0.125{let end=newer_age.unwrap_or(0.0);((age-0.250).max(end).max(0.0)/bin_seconds).floor() as usize}else{y};if first>=HISTORY{break;}for bin in first..=y.min(HISTORY-1){for x in 0..POINTS{self.wf_bins[bin][x]=self.wf_bins[bin][x].max(row.values[self.wf_source][x]);}}newer_age=Some(age);}}}(seconds,history.len(),key,rebuild)};ui.label(format!("Recorded history: {:.1} s | {} / {} frames",history_seconds,history_count,HISTORY_CAPACITY));ui.separator();ui.label(format!("Waterfall | {} RSSI | {} | Peak / held samples | Newest at top",["MIN","AVG","MAX"][self.wf_source],duration_label(self.wf_duration)));let mut rgba=Vec::new();if rebuild{rgba.reserve(POINTS*HISTORY*4);for row in &self.wf_bins{for &v in row{let c=waterfall_color(v,self.wf_low,self.wf_high);rgba.extend_from_slice(&[c.r(),c.g(),c.b(),255]);}}}let mut cursor_info=String::from("Move cursor over waterfall"); let (cursor_rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),22.0),egui::Sense::hover());if rebuild{let image = egui::ColorImage::from_rgba_unmultiplied([POINTS, HISTORY], &rgba);
                if let Some(texture) = self.wf_texture.as_mut() {
                    texture.set(image, egui::TextureOptions::NEAREST);
                } else {
                    self.wf_texture = Some(ui.ctx().load_texture(
                        "waterfall",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
                self.wf_cache_key=Some(cache_key);} if let Some(texture) = &self.wf_texture {
                    Plot::new("waterfall_plot")
                        .allow_zoom(false)
                        .allow_scroll(false)
                        .y_axis_min_width(64.0)
                        .height(wf_height)
                        .link_axis(egui::Id::unique("frequency_axis"), [true, false])
                        .link_cursor(egui::Id::unique("frequency_cursor"), [true, false])
                        .allow_drag([true, false])
                        .allow_axis_zoom_drag([true, false])
                        .show_grid(false)
                        .include_x(2401.0)
                        .include_x(2481.0)
                        .include_y(-span)
                        .include_y(0.0)
                        .x_axis_label("Frequency (MHz)")
                        .y_axis_label("Age (s)")
                        .show(ui, |plot_ui| {
                            if fit_view || plot_ui.response().double_clicked() { plot_ui.set_auto_bounds([false,false]);
                                plot_ui.set_plot_bounds_x(2401.0..=2481.0);
                            }
                            if plot_ui.response().contains_pointer() {
                                let delta = plot_ui.ctx().input(|i| {
                                    if i.modifiers.ctrl {
                                        0.0
                                    } else {
                                        i.smooth_scroll_delta.y
                                    }
                                });
                                if delta.abs() > 0.01 {
                                    let factor = (delta * 0.005).exp().clamp(0.5, 2.0);
                                    plot_ui.zoom_bounds_around_hovered(egui::vec2(factor, 1.0));
                                }
                            }
                            plot_ui.set_plot_bounds_y(-span..=0.0);if plot_ui.response().contains_pointer(){if let Some(pos)=plot_ui.pointer_coordinate(){if pos.x>=2401.0 && pos.x<2481.0 && pos.y<=0.0 && pos.y> -span{let x=((pos.x-2401.0)/2.0).floor() as usize;let y=((-pos.y/bin_seconds).floor() as usize).min(HISTORY-1);let freq=2402+2*x;let rssi=self.wf_bins[y][x];let age=y as f64*bin_seconds;cursor_info=if rssi != -128{format!("{} MHz | Peak: {} dBm | Age: {:.3}-{:.3} s | {}",freq,rssi,age,age+bin_seconds,["MIN","AVG","MAX"][self.wf_source])}else{format!("{} MHz | Age: {:.3} s | No valid data",freq,-pos.y)};}}}plot_ui.image(PlotImage::new(
                                "Waterfall",
                                texture.id(),
                                PlotPoint::new(2441.0,-span/2.0),
                                egui::vec2(80.0,span as f32),
                            ));
                        });
                }
                ui.painter().text(cursor_rect.left_center(),egui::Align2::LEFT_CENTER,cursor_info,egui::FontId::proportional(14.0),ui.visuals().text_color());
                ui.horizontal(|ui| {
                    ui.label(format!("{} dBm", self.wf_low));
                    let width = (ui.available_width() - 80.0).max(40.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(width, 12.0), egui::Sense::hover());
                    for i in 0..128 {
                        let a = i as f32 / 128.0;
                        let b = (i + 1) as f32 / 128.0;
                        let v = self.wf_low as f32 + (self.wf_high - self.wf_low) as f32 * a;
                        let color = waterfall_color(v.round() as i8, self.wf_low, self.wf_high);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(rect.left() + rect.width() * a, rect.top()),
                                egui::pos2(rect.left() + rect.width() * b, rect.bottom()),
                            ),
                            0.0,
                            color,
                        );
                    }
                    ui.label(format!("{} dBm", self.wf_high));
                }); waterfall_area=Some(egui::Rect::from_min_max(egui::pos2(ui.max_rect().min.x,waterfall_top),egui::pos2(ui.max_rect().max.x,ui.cursor().min.y)));} if self.png_requested{self.png_requested=false;let area=match self.png_mode{0=>Some(spectrum_area),1=>waterfall_area,_=>waterfall_area.map(|r|spectrum_area.union(r))};if let Some(rect)=area{self.export_png(ui.ctx().clone(),rect.intersect(ui.clip_rect()));}}
        });
        if running {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/app.rgba")).to_vec(),
                width: 256, height: 256,
            })
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([800.0, 500.0]),
        renderer: eframe::Renderer::Glow,
        persist_window: true,
        ..Default::default()
    };
    eframe::run_native(
        "CC2540 Spectrum Analyzer / BLE Scanner",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            let mut app = SpectrumApp::default();
            if let Some(storage) = cc.storage {
                app.ble_view.filter.known=eframe::get_value(storage,"cc2540_known_devices_v1").unwrap_or_default();
                if let Some(settings) =
                    eframe::get_value::<AppSettings>(storage, "cc2540_settings_v1")
                {
                    settings.apply(&mut app);
                    app.first_view = false;
                }
            }
            Ok(Box::new(app))
        }),
    )
}
