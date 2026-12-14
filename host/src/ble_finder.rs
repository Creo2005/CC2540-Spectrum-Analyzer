use super::*;
use cc2540_spectrum::ble::BleAddress;
use cc2540_spectrum::ble_devices::BleDevice;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Finder {
    selected: Option<BleAddress>,
    draft: String,
    baseline: Option<f64>,
}

pub(super) fn known(ui: &mut egui::Ui, state: &BleWorkerState, view: &mut BleGuiState) {
    ui.collapsing(
        format!("Known Devices ({})", view.filter.known.len()),
        |ui| {
            if view.filter.known.is_empty() {
                ui.label("Select a device and save a custom name.");
            }
            let mut items: Vec<_> = view.filter.known.iter().collect();
            items.sort_by_key(|(_, n)| n.to_lowercase());
            let mut remove = None;
            egui::ScrollArea::vertical()
                .id_salt("saved_addresses")
                .max_height(130.)
                .show(ui, |ui| {
                    for (&address, name) in items {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    state.database.get(&address).is_some(),
                                    egui::Button::new(name.as_str()),
                                )
                                .clicked()
                            {
                                view.selected = Some(address);
                                view.frozen_device = None;
                            }
                            ui.monospace(address.to_string());
                            ui.label(format!("{:?}", address.address_type));
                            if ui.small_button("Forget").clicked() {
                                remove = Some(address);
                            }
                        });
                    }
                });
            if let Some(a) = remove {
                view.filter.known.remove(&a);
                if view.finder.selected == Some(a) {
                    view.finder = Finder::default();
                }
            }
        },
    );
}

fn recent(
    samples: &std::collections::VecDeque<cc2540_spectrum::ble_devices::BleRssiSample>,
    now: Instant,
) -> Option<f64> {
    let mut sum = 0i32;
    let mut n = 0;
    for sample in samples.iter().rev().take(15) {
        if now.saturating_duration_since(sample.time) <= Duration::from_secs(3) {
            sum += i32::from(sample.rssi_dbm);
            n += 1;
        }
    }
    if n == 0 {
        None
    } else {
        Some(sum as f64 / n as f64)
    }
}

impl Finder {
    pub(super) fn panel(
        &mut self,
        ui: &mut egui::Ui,
        d: &BleDevice,
        filter: &mut BleDeviceFilter,
        live: bool,
        now: Instant,
    ) {
        let key = d.address;
        if self.selected != Some(key) {
            *self = Self {
                selected: Some(key),
                draft: filter.known.get(&key).cloned().unwrap_or_default(),
                baseline: None,
            };
        }
        let id = d.metadata.identify();
        ui.horizontal_wrapped(|ui| {
            icon(ui, id.kind);
            ui.strong(id.kind);
            ui.label(format!("Confidence: {}", id.confidence));
        });
        ui.weak(id.source);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("Custom name")
                    .desired_width(145.)
                    .char_limit(60),
            );
            if ui
                .add_enabled(!self.draft.trim().is_empty(), egui::Button::new("Save"))
                .clicked()
            {
                filter.known.insert(key, self.draft.trim().to_owned());
            }
            if filter.known.contains_key(&key) && ui.button("Forget").clicked() {
                filter.known.remove(&key);
                self.draft.clear();
            }
        });
        if key.address_type != BleAddressType::Public {
            ui.weak("Saved by address. A rotating address may change.");
        }
        let signal = if live {
            recent(&d.rssi_history, now)
        } else {
            None
        };
        if !live {
            self.baseline = None;
        }
        if let Some(base) = self.baseline {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong("Find Device");
                    if ui.small_button("Stop finding").clicked() {
                        self.baseline = None;
                    }
                });
                if let Some(value) = signal {
                    let delta = value - base;
                    let label = if delta >= 3. {
                        "Stronger"
                    } else if delta <= -3. {
                        "Weaker"
                    } else {
                        "Steady"
                    };
                    ui.add(
                        egui::ProgressBar::new(((value + 100.) / 65.).clamp(0., 1.) as f32)
                            .text(format!("{value:.1} dBm")),
                    );
                    ui.label(format!("{label}  {delta:+.1} dB  |  Start {base:.1} dBm"));
                    if ui.small_button("Reset baseline").clicked() {
                        self.baseline = Some(value);
                    }
                } else {
                    ui.colored_label(egui::Color32::YELLOW, "No signal in the last 3 seconds");
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        } else if ui
            .add_enabled(signal.is_some(), egui::Button::new("Find Device"))
            .on_disabled_hover_text("Resume live scanning and wait for a fresh packet.")
            .clicked()
        {
            self.baseline = signal;
        }
    }
}

pub(super) fn icon(ui: &mut egui::Ui, kind: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(18., 18.), egui::Sense::hover());
    let p = ui.painter();
    let pt = |x, y| r.min + egui::vec2(x, y);
    let color = if kind == "Unknown" {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().hyperlink_color
    };
    let stroke = egui::Stroke::new(1.5, color);
    let rect = |x, y, w, h, rad: u8| {
        p.rect_stroke(
            egui::Rect::from_min_size(pt(x, y), egui::vec2(w, h)),
            rad,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    let line = |x, y, u, v| {
        p.line_segment([pt(x, y), pt(u, v)], stroke);
    };
    match kind {
        "Mouse" => {
            rect(3., 0., 12., 18., 6);
            line(9., 3., 9., 7.);
        }
        "Speaker" | "Speakerphone" | "Soundbar" => {
            rect(2., 0., 14., 18., 3);
            p.circle_stroke(pt(9., 11.), 3.3, stroke);
            p.circle_filled(pt(9., 4.), 1.4, color);
        }
        "Scale" => {
            rect(1., 1., 16., 16., 4);
            rect(5., 4., 8., 4., 1);
        }
        "Watch" => {
            rect(5., 0., 8., 18., 2);
            rect(2., 3., 14., 12., 4);
        }
        "Phone" => {
            rect(3., 0., 12., 18., 3);
            line(7., 14., 11., 14.);
        }
        "Keyboard" | "Input device" => {
            rect(0., 3., 18., 12., 2);
            line(5., 11., 13., 11.);
            for x in [4., 9., 14.] {
                p.circle_filled(pt(x, 7.), 1., color);
            }
        }
        "Computer" => {
            rect(0., 1., 18., 12., 2);
            line(9., 13., 9., 16.);
            line(5., 16., 13., 16.);
        }
        "Joystick" | "Gamepad" => {
            rect(0., 3., 18., 12., 5);
            line(3., 9., 8., 9.);
            line(5.5, 6.5, 5.5, 11.5);
            p.circle_filled(pt(13., 9.), 1.8, color);
        }
        "Unknown" => {
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(16.),
                color,
            );
        }
        _ => {
            p.circle_stroke(r.center(), 7., stroke);
            p.circle_filled(r.center(), 3., color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc2540_spectrum::ble_devices::BleRssiSample;
    use std::collections::HashMap;
    struct Memory(HashMap<String, String>);
    impl eframe::Storage for Memory {
        fn get_string(&self, k: &str) -> Option<String> {
            self.0.get(k).cloned()
        }
        fn set_string(&mut self, k: &str, v: String) {
            self.0.insert(k.into(), v);
        }
        fn remove_string(&mut self, k: &str) {
            self.0.remove(k);
        }
        fn flush(&mut self) {}
    }
    #[test]
    fn saved_names_roundtrip() {
        let mut storage = Memory(HashMap::new());
        let mut addr = BleAddress::decode(&[1, 2, 3, 4, 5, 6], false).unwrap();
        let mut saved = HashMap::new();
        saved.insert(
            addr,
            String::from("\u{41c}\u{43e}\u{44f} \u{43c}\u{438}\u{448}\u{430}"),
        );
        addr.address_type = BleAddressType::NonResolvablePrivate;
        saved.insert(addr, String::from("Other"));
        eframe::set_value(&mut storage, "cc2540_known_devices_v1", &saved);
        let loaded: HashMap<BleAddress, String> =
            eframe::get_value(&storage, "cc2540_known_devices_v1").unwrap();
        assert_eq!(loaded, saved);
    }
    #[test]
    fn finder_expires_and_excludes_old_values() {
        let now = Instant::now();
        let sample = |time, rssi_dbm| BleRssiSample {
            time,
            rssi_dbm,
            channel: 37,
        };
        let data = [
            sample(now, -100),
            sample(now + Duration::from_secs(4), -55),
            sample(now + Duration::from_secs(5), -45),
        ]
        .into();
        assert_eq!(recent(&data, now + Duration::from_secs(5)), Some(-50.));
        assert_eq!(recent(&data, now + Duration::from_secs(9)), None);
    }
}

#[derive(Default)]
pub(super) struct WindowsList {
    pending: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    result: Option<Result<String, String>>,
}
#[cfg(windows)]
fn windows_devices() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("No SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = r#"
    $ErrorActionPreference='Stop'
    [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
    foreach ($d in Get-PnpDevice -PresentOnly) {
        if ($d.InstanceId -match '^(BTHLE|BTHENUM)\\DEV_([0-9A-F]{12})\\') {
            $Matches[1]+'|'+$Matches[2]+'|'+$d.FriendlyName
        }
    }"#;
    let out = std::process::Command::new(exe)
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Windows device list unavailable".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
#[cfg(not(windows))]
fn windows_devices() -> Result<String, String> {
    Err("Requires Windows".into())
}

fn parse_row(line: &str) -> Option<(&str, String, &str)> {
    let mut fields = line.splitn(3, '|');
    let kind = match fields.next()? {
        "BTHLE" => "BLE",
        "BTHENUM" => "Classic",
        _ => return None,
    };
    let mac = fields.next()?;
    if mac.len() != 12 || !mac.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let formatted = (0..6)
        .map(|i| &mac[2 * i..2 * i + 2])
        .collect::<Vec<_>>()
        .join(":")
        .to_ascii_uppercase();
    Some((kind, formatted, fields.next()?))
}
impl WindowsList {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &BleWorkerState,
        selected: &mut Option<BleAddress>,
        frozen: &mut Option<BleDevice>,
    ) {
        ui.collapsing("Windows Bluetooth", |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.pending.is_none(), egui::Button::new("Refresh"))
                    .clicked()
                {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.pending = Some(rx);
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(windows_devices());
                        ctx.request_repaint();
                    });
                }
                if let Some(rx) = &self.pending {
                    match rx.try_recv() {
                        Ok(rows) => {
                            self.result = Some(rows);
                            self.pending = None;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            self.pending = None;
                        }
                        Err(_) => {
                            ui.spinner();
                        }
                    }
                }
                ui.weak("Windows inventory. Only matching BLE addresses have scanner data.");
            });
            match &self.result {
                Some(Ok(rows)) => {
                    if rows.trim().is_empty() {
                        ui.label("No Bluetooth device entries.");
                    }
                    egui::ScrollArea::vertical()
                        .max_height(120.)
                        .id_salt("windows_inventory")
                        .show(ui, |ui| {
                            for (kind, mac, name) in rows.lines().filter_map(parse_row) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.strong(name);
                                    ui.label(kind);
                                    ui.monospace(&mac);
                                    if kind == "BLE" {
                                        if let Some(a) = state.database.devices.keys().find(|a| {
                                            a.address_type == BleAddressType::Public
                                                && a.to_string() == mac
                                        }) {
                                            if ui.small_button("Inspect BLE").clicked() {
                                                *selected = Some(*a);
                                                *frozen = None;
                                            }
                                        } else {
                                            ui.weak("No public address match");
                                        }
                                    } else {
                                        ui.weak("Classic audio/data outside BLE scan");
                                    }
                                });
                            }
                        });
                }
                Some(Err(e)) => {
                    ui.label(e);
                }
                _ => {}
            }
        });
    }
}
#[test]
fn windows_address_order() {
    assert_eq!(
        parse_row("BTHLE|AABBCC010203|X3-5.2 Mouse"),
        Some(("BLE", "AA:BB:CC:01:02:03".into(), "X3-5.2 Mouse"))
    );
    assert_eq!(
        parse_row("BTHENUM|AABBCC010203|SoundCore Pro").unwrap().0,
        "Classic"
    );
    assert!(parse_row("BTHLE|ABCD|Test").is_none());
}
