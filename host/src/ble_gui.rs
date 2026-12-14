#[path="ble_finder.rs"]
mod finder;
use eframe::egui;
use cc2540_spectrum::ble_worker::BleWorkerState;
use cc2540_spectrum::ble_devices::{BleDeviceFilter,BleDeviceSort};
use std::time::Instant;

use cc2540_spectrum::ble::BleAddressType;

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
enum InspectorTab {
    #[default]
    Advertising,
    RawHex,
    Statistics,
}

#[derive(Default)]
pub struct BleGuiState {
    pub filter: BleDeviceFilter,
    finder: finder::Finder,
    windows: finder::WindowsList,
    pub sort: BleDeviceSort,
    pub ascending: bool,
    frozen_device: Option<cc2540_spectrum::ble_devices::BleDevice>,
    inspector_tab: InspectorTab,
    pub selected: Option<cc2540_spectrum::ble::BleAddress>,
}

pub fn show_device_table(ui:&mut egui::Ui,state:&BleWorkerState,view:&mut BleGuiState) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        search_field(ui, &mut view.filter.search);
        ui.checkbox(&mut view.filter.active_only,"Active only");
        ui.checkbox(&mut view.filter.named_only,"Named only");
        ui.checkbox(&mut view.filter.known_only,"Known only");
        if ui.button("Reset filters").clicked(){
            view.filter=BleDeviceFilter{known:std::mem::take(&mut view.filter.known),..Default::default()};
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Min RSSI:");
        let mut min=view.filter.min_rssi.unwrap_or(-110);
        if ui.add(egui::Slider::new(&mut min,-110..=-20).suffix(" dBm")).changed(){view.filter.min_rssi=if min == -110 {None}else{Some(min)};}
        egui::ComboBox::from_id_salt("ble_channel_filter").selected_text(view.filter.channel.map_or("All channels".into(),|v|format!("CH{}",v))).show_ui(ui,|ui| {
            ui.selectable_value(&mut view.filter.channel,None,"All channels");
            for ch in [37u8,38,39]{ui.selectable_value(&mut view.filter.channel,Some(ch),format!("CH{}",ch));}
        });
        egui::ComboBox::from_id_salt("ble_address_filter").selected_text(view.filter.address_type.map_or("All address types".into(),|v|format!("{:?}",v))).show_ui(ui,|ui| {
            ui.selectable_value(&mut view.filter.address_type,None,"All address types");
            for t in [BleAddressType::Public,BleAddressType::RandomStatic,BleAddressType::ResolvablePrivate,BleAddressType::NonResolvablePrivate,BleAddressType::ReservedRandom]{ui.selectable_value(&mut view.filter.address_type,Some(t),format!("{:?}",t));}
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Sort by:");
        let options = [(BleDeviceSort::Address,"MAC Address"),
            (BleDeviceSort::Name,"Name"),
            (BleDeviceSort::DeviceType,"Device Type"),
            (BleDeviceSort::Company,"Company / hint"),
            (BleDeviceSort::RssiCurrent,"RSSI"),
            (BleDeviceSort::RssiAverage,"Average RSSI"),
            (BleDeviceSort::RssiEma,"EMA RSSI"),
            (BleDeviceSort::PacketCount,"Packets"),
            (BleDeviceSort::FirstSeen,"First Seen"),
            (BleDeviceSort::LastSeen,"Last Seen")];
        let selected = options.iter().find(|(v,_)| *v == view.sort).map_or("", |(_,label)| *label);
        egui::ComboBox::from_id_salt("ble_sort").width(130.0).selected_text(selected).show_ui(ui,|ui| {
            for (v,label) in options { ui.selectable_value(&mut view.sort,v,label); }
        });
        ui.checkbox(&mut view.ascending,"Ascending");
    });
    view.windows.show(ui,state,&mut view.selected,&mut view.frozen_device);
    finder::known(ui,state,view);
    let now=Instant::now();
    let devices=state.database.query(&view.filter,view.sort,!view.ascending,now);
    ui.separator();
    ui.heading(format!("BLE Devices ({}/{})",devices.len(),state.database.len()));
    ui.label(format!("Addresses: {} | Active: {}",state.database.len(),state.database.active_count(now)));
    egui::Panel::right("ble_device_inspector").resizable(true).default_size(310.0).min_size(250.0).show(ui,|ui| {
        show_device_inspector(ui,state,view,now);
    });
    egui::ScrollArea::both().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height(ui.available_height()).auto_shrink([false,false]).id_salt("ble_device_table").show(ui,|ui| {
        egui::Grid::new("ble_devices_grid").striped(true).min_col_width(45.0).spacing([12.0,6.0]).show(ui,|ui| {
            for name in ["MAC Address","Name","Device Type","Company / hint","Address Type","RSSI","AVG","EMA","Packets","CH37","CH38","CH39","Last Seen"] {ui.strong(name);}
            ui.end_row();
            for d in devices {
                if ui.selectable_label(view.selected==Some(d.address),egui::RichText::new(d.address.to_string()).monospace()).clicked(){view.selected=Some(d.address);view.frozen_device=None;}
                let alias=view.filter.known.get(&d.address);
                ui.label(alias.map(String::as_str).or_else(||d.display_name()).unwrap_or("-")).on_hover_text(d.display_name().unwrap_or("No advertised name"));
                let id=d.metadata.identify();
                ui.horizontal(|ui|{
                    finder::icon(ui,id.kind);
                    ui.label(id.kind).on_hover_text(format!("Confidence: {} ({})",id.confidence,id.source));
                });
                let vendor=d.vendor_label();
                ui.add_sized([157.0,18.0],egui::Label::new(&vendor).truncate()).on_hover_text(vendor);
                ui.label(format!("{:?}",d.address.address_type));
                let color=if d.rssi_current>=-55 {egui::Color32::LIGHT_GREEN}else if d.rssi_current>=-75 {egui::Color32::YELLOW}else{egui::Color32::LIGHT_RED};
                ui.colored_label(color,format!("{} dBm",d.rssi_current));
                ui.label(format!("{:.1}",d.rssi_average()));
                ui.label(format!("{:.1}",d.rssi_ema));
                ui.label(d.packet_count.to_string());
                for n in d.channel_counts {ui.label(n.to_string());}
                ui.label(format!("{:.1} s",d.idle_time(now).as_secs_f64()));
                ui.end_row();
            }
        });
    });
}


fn show_device_inspector(ui:&mut egui::Ui,state:&BleWorkerState,view:&mut BleGuiState,now:Instant) {
    ui.horizontal(|ui| {
        ui.heading("Device Inspector");
        if ui.button("Clear").clicked(){view.selected=None;view.frozen_device=None;view.finder=finder::Finder::default();}
    });
    ui.separator();
    let Some(address)=view.selected else {ui.label("Select a MAC address in the device table.");return;};
    ui.horizontal(|ui| {
        if view.frozen_device.is_some() {
            if ui.button("Resume").clicked(){view.frozen_device=None;}
            ui.colored_label(egui::Color32::YELLOW,"FROZEN");
        }else{
            if ui.button("Freeze").clicked(){view.frozen_device=state.database.get(&address).cloned();}
            ui.colored_label(egui::Color32::LIGHT_GREEN,"LIVE");
        }
    });
    let Some(d)=view.frozen_device.as_ref().or_else(||state.database.get(&address)) else {ui.label("Selected device is no longer available.");return;};
    ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut view.inspector_tab,InspectorTab::Advertising,"Advertising Data");
            ui.selectable_value(&mut view.inspector_tab,InspectorTab::RawHex,"Raw HEX");
            ui.selectable_value(&mut view.inspector_tab,InspectorTab::Statistics,"Statistics");
        });
    ui.separator();
    egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height(ui.available_height()).auto_shrink([false,false]).id_salt(("ble_inspector_scroll",format!("{:?}",view.inspector_tab))).show(ui,|ui| {
        ui.heading(view.filter.known.get(&address).map(String::as_str).or_else(||d.display_name()).unwrap_or("Unknown device"));
        view.finder.panel(ui,d,&mut view.filter,state.running && view.frozen_device.is_none(),now);
        if let Some(brand)=d.brand_hint(){ui.label(format!("Likely brand (name): {brand}"));}
        if let Some(owner)=cc2540_spectrum::vendor::owner(d.address){ui.label(format!("IEEE address owner: {owner}"));}
        ui.monospace(d.address.to_string());
        ui.label(format!("{:?}",d.address.address_type));
        let active=d.is_active(now,state.database.limits().active_timeout);
        ui.colored_label(if active{egui::Color32::LIGHT_GREEN}else{egui::Color32::GRAY},if active{"Active"}else{"Inactive"});
        ui.separator();
        ui.strong("Signal strength");
        egui::Grid::new("ble_inspector_rssi").striped(true).show(ui,|ui| {
            for (label,value) in [("Current",format!("{} dBm",d.rssi_current)),("Minimum",format!("{} dBm",d.rssi_min)),("Maximum",format!("{} dBm",d.rssi_max)),("Average",format!("{:.2} dBm",d.rssi_average())),("EMA",format!("{:.2} dBm",d.rssi_ema))]{ui.label(label);ui.label(value);ui.end_row();}
        });
        ui.separator();
        show_rssi_history(ui,d,now);
        ui.separator();
        
        ui.separator();
        match view.inspector_tab {
            InspectorTab::Advertising=>{show_advertising_data(ui,d);return;},
            InspectorTab::RawHex=>{show_raw_packet(ui,&d.last_packet);return;},
            InspectorTab::Statistics=>{},
        }
        ui.strong("Device statistics");
        ui.label(format!("Packets: {}",d.packet_count));
        ui.label(format!("First seen: {:.1} s ago",d.age(now).as_secs_f64()));
        ui.label(format!("Last seen: {:.1} s ago",d.idle_time(now).as_secs_f64()));
        for (i,count) in d.channel_counts.iter().enumerate(){ui.label(format!("CH{}: {}",37+i,count));}
        ui.separator();
        ui.strong("PDU statistics");
        let mut counts:Vec<_>=d.pdu_counts.iter().collect();
        counts.sort_by_key(|(kind,_)|kind.name());
        for (kind,count) in counts {ui.label(format!("{}: {}",kind.name(),count));}
        ui.separator();
        ui.strong("Last packet");
        ui.label(format!("Frame ID: {}",d.last_packet.packet.frame_id));
        ui.label(format!("PDU: {}",d.last_packet.header.pdu_type.name()));
        ui.label(format!("Channel: {}",d.last_packet.packet.channel));
        ui.label(format!("Frequency: {} MHz",d.last_packet.packet.frequency_mhz()));
        ui.label(format!("CRC24: {}",if d.last_packet.crc_valid{"OK"}else{"BAD"}));
    });
}


fn show_rssi_history(ui:&mut egui::Ui,d:&cc2540_spectrum::ble_devices::BleDevice,now:Instant) {
    use egui_plot::{Plot,Line,Points,PlotPoints,Legend};
    ui.strong("RSSI History");
    ui.label(format!("Samples: {} / 256",d.rssi_history.len()));
    let history:Vec<[f64;2]>=d.rssi_history.iter().map(|s|[-now.saturating_duration_since(s.time).as_secs_f64(),s.rssi_dbm as f64]).collect();
    Plot::new(("ble_rssi_history",d.address.to_string())).height(180.0).allow_scroll(false).allow_zoom(false).legend(Legend::default()).x_axis_label("Time (s)").y_axis_label("dBm").include_y(-100.0).include_y(-30.0).show(ui,|plot_ui| {
        plot_ui.line(Line::new("RSSI",PlotPoints::from(history)).color(egui::Color32::GRAY).width(1.0));
        for (channel,color) in [(37u8,egui::Color32::LIGHT_GREEN),(38u8,egui::Color32::LIGHT_BLUE),(39u8,egui::Color32::from_rgb(255,165,0))] {
            let points:Vec<[f64;2]>=d.rssi_history.iter().filter(|s|s.channel==channel).map(|s|[-now.saturating_duration_since(s.time).as_secs_f64(),s.rssi_dbm as f64]).collect();
            if !points.is_empty(){plot_ui.points(Points::new(format!("CH{}",channel),PlotPoints::from(points)).color(color).radius(2.5));}
        }
    });
}


fn hex_bytes(data:&[u8])->String {
    data.iter().map(|b|format!("{:02X}",b)).collect::<Vec<_>>().join(" ")
}

fn show_advertising_data(ui:&mut egui::Ui,d:&cc2540_spectrum::ble_devices::BleDevice) {
    let m=&d.metadata;
    ui.strong("Accumulated advertising metadata");
    if let Some(n)=&m.local_name {ui.label(format!("Local Name: {}",n.name));ui.label(format!("Complete Name: {}",n.complete));}
    if let Some(f)=&m.flags {ui.label(format!("Flags: 0x{:02X}",f.raw));ui.label(format!("LE General Discoverable: {}",f.general_discoverable));ui.label(format!("BR/EDR Not Supported: {}",f.bredr_not_supported));}
    if let Some(v)=m.tx_power_dbm {ui.label(format!("TX Power: {} dBm",v));}
    if let Some(v)=m.appearance {ui.label(format!("Appearance: 0x{:04X}",v));}
    if let Some(v)=m.advertising_interval_units {ui.label(format!("Advertising Interval: {:.3} ms",v as f64*0.625));}
    ui.separator();
    ui.strong("Manufacturer Data (Bluetooth Company ID)");
    if m.manufacturers.is_empty(){ui.label("No Company ID advertised");}
    for (id,data) in &m.manufacturers {
        ui.label(format!("0x{:04X} - {}",id,cc2540_spectrum::ble::company_name(*id).unwrap_or("Unknown company")));
        ui.monospace(hex_bytes(data));
    }
    ui.separator();
    ui.strong("Service UUIDs");
    for uuid in m.service_uuids.values(){ui.label(format!("{} {}",uuid,uuid.service_name().unwrap_or("")));}
    ui.strong("Solicitation UUIDs");
    for uuid in m.solicitation_uuids.values(){ui.label(format!("{} {}",uuid,uuid.service_name().unwrap_or("")));}
    ui.separator();
    ui.strong("Service Data");
    for v in m.service_data.values(){ui.label(format!("{} {}",v.uuid,v.uuid.service_name().unwrap_or("")));ui.monospace(hex_bytes(&v.data));}
    ui.separator();
    ui.strong("Last packet AD Structures");
    ui.label(format!("Frame ID: {:010}",d.last_packet.packet.frame_id));
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),220.0),egui::Layout::top_down(egui::Align::Min),|ui| {
        ui.set_height(220.0);
        egui::ScrollArea::vertical().id_salt("last_ad_fixed").max_height(220.0).min_scrolled_height(220.0).auto_shrink([false,false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui,|ui| {
            if let Some(ad)=&d.last_packet.advertising {
                for a in &ad.structures {
                    ui.label(format!("Offset {} | 0x{:02X} | {}",a.offset,a.ad_type,a.type_name()));
                    ui.monospace(hex_bytes(&a.data));
                }
                if let Some(offset)=ad.malformed_offset {ui.colored_label(egui::Color32::LIGHT_RED,format!("Malformed AD at offset {}",offset));}
            }else{ui.label("No advertising data in last packet");}
        });
    });
}

pub(crate) fn show_raw_packet(ui:&mut egui::Ui,p:&cc2540_spectrum::ble::BleDecodedPacket) {
    ui.strong("Raw BLE PDU + CRC24");
    ui.label(format!("Frame ID: {}",p.packet.frame_id));
    ui.label(format!("PDU Type: {}",p.header.pdu_type.name()));
    ui.label(format!("Channel: {} / {} MHz",p.packet.channel,p.packet.frequency_mhz()));
    ui.label(format!("RSSI: {} dBm",p.packet.rssi_dbm));
    ui.label(format!("Payload Length: {}",p.header.payload_length));
    ui.label(format!("TxAdd: {} | RxAdd: {} | ChSel: {}",p.header.tx_add,p.header.rx_add,p.header.ch_sel));
    ui.label(format!("RF Flags: 0x{:02X}",p.packet.flags));
    ui.label(format!("Receiver Metadata: 0x{:02X}",p.packet.receiver_metadata));
    ui.separator();
    for (i,chunk) in p.packet.data.chunks(8).enumerate(){ui.monospace(format!("{:04X}: {}",i*8,hex_bytes(chunk)));}
    ui.separator();
    ui.label(format!("CRC24 Received: {:06X}",p.crc_received));
    ui.label(format!("CRC24 Calculated: {:06X}",p.crc_calculated));
    ui.colored_label(if p.crc_valid{egui::Color32::LIGHT_GREEN}else{egui::Color32::LIGHT_RED},if p.crc_valid{"CRC24 OK"}else{"CRC24 BAD"});
    if ui.button("Copy Raw HEX").clicked(){ui.ctx().copy_text(hex_bytes(&p.packet.data));}
    for e in &p.errors{ui.colored_label(egui::Color32::LIGHT_RED,e);}
}


pub fn show_diagnostics(ui:&mut egui::Ui,s:&BleWorkerState) {
    ui.separator();
    egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height(ui.available_height()).auto_shrink([false,false]).id_salt("ble_diagnostics_scroll").show(ui,|ui| {
        ui.heading("BLE Channel Statistics");
        egui::Grid::new("ble_channel_stats").striped(true).spacing([20.0,6.0]).show(ui,|ui| {
            for label in ["Channel","Frequency","Session RX","Share","RF CRC OK","RF CRC BAD","RF Errors","Visits"]{ui.strong(label);}
            ui.end_row();
            for i in 0..3 {
                ui.label(format!("CH{}",37+i));
                ui.label(format!("{} MHz",[2402,2426,2480][i]));
                ui.label(s.channels[i].to_string());
                ui.label(format!("{:.1}%",100.0*s.channels[i] as f64/s.packets.max(1) as f64));
                if let Some(c)=&s.channel_status {
                    ui.label(c.packets_ok[i].to_string());
                    ui.label(c.packets_crc_bad[i].to_string());
                    ui.label(c.packets_error[i].to_string());
                    ui.label(c.visits[i].to_string());
                }else{for _ in 0..4{ui.label("-");}}
                ui.end_row();
            }
        });
        ui.label("Session RX: host session. RF counters and visits: firmware cumulative.");
        ui.separator();
        ui.heading("Channel Switching");
        if let Some(c)=&s.channel_status {
            ui.label(format!("Switches: {} | Busy: {} | Errors: {}",c.switches,c.switch_busy,c.switch_errors));
        }
        ui.separator();
        ui.heading("RF / ISR / DMA");
        if let Some(v)=&s.isr_status {
            egui::Grid::new("ble_isr_stats").striped(true).show(ui,|ui| {
                for (name,value) in [("RF Events",v.rf_events),("DMA Completed",v.dma_completed),("RF Buffer Dropped",v.buffer_dropped),("RF Errors",v.rf_errors),("DMA Timeouts",v.dma_timeouts),("Simultaneous RF Flags",v.flag_both),("Software CRC24 OK",v.sw_crc_ok),("Software CRC24 BAD",v.sw_crc_bad)] {ui.label(name);ui.label(value.to_string());ui.end_row();}
            });
        }
        ui.separator();
        ui.heading("USB Transport / Firmware Queue");
        if let Some(v)=&s.status {
            ui.label(format!("Frames encoded: {} | Submitted: {}",v.frames_encoded,v.frames_submitted));
            ui.label(format!("Queue: {} / {} | High water: {}",v.queue_count,v.queue_capacity,v.queue_high_water));
            ui.label(format!("Restarts: {} | Invalid packets: {}",v.restarts,v.invalid_packets));
        }
        ui.label(format!("Invalid frames: {} | Decode errors: {} | CRC24 bad: {}",s.invalid_frames,s.decode_errors,s.crc_bad));
        ui.separator();
        ui.heading("Host Packet Buffer");
        let capacity=cc2540_spectrum::ble_worker::BLE_PACKET_BUFFER_CAPACITY;
        ui.add(egui::ProgressBar::new(s.packet_buffer.len() as f32/capacity as f32).text(format!("{} / {}",s.packet_buffer.len(),capacity)));
        ui.label(format!("Oldest records evicted: {}",s.packet_buffer_evicted));
        ui.label("Buffer eviction is not USB packet loss.");
        ui.separator();
        ui.heading("Device Database");
        ui.label(format!("Accepted: {} | Rejected CRC: {} | Rejected address: {}",s.database.accepted_packets,s.database.rejected_crc,s.database.rejected_address));
        ui.label(format!("Addresses: {} | Expired: {} | Evicted: {}",s.database.len(),s.database.expired_devices,s.database.evicted_devices));
    });
}

fn search_field(ui: &mut egui::Ui, text: &mut String) -> egui::Response {
    ui.add(egui::TextEdit::singleline(text)
        .hint_text("MAC / Name / Type / Company / UUID")
        .desired_width(220.0))
}

#[test]
fn paste_into_ble_search() {
    let ctx = egui::Context::default();
    let mut filter = BleDeviceFilter::default();
    ctx.run_ui(Default::default(), |ui| {
        search_field(ui, &mut filter.search).request_focus();
    }).drop_without_applying_deltas();
    let input = egui::RawInput {
        events: vec![egui::Event::Paste("15FA".into())],
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        search_field(ui, &mut filter.search);
    }).drop_without_applying_deltas();
    assert_eq!(filter.search, "15FA");
}
