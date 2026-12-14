#[derive(Clone)] struct HistorySnapshot(Option<std::sync::Arc<std::collections::VecDeque<cc2540_spectrum::ble_worker::BlePacketRecord>>>);
use eframe::egui;
use cc2540_spectrum::ble_worker::{BleWorkerState,BLE_PACKET_BUFFER_CAPACITY};

pub fn show_packet_history(ui:&mut egui::Ui,state:&BleWorkerState) {
    ui.separator();
    ui.heading("Packet History");
    ui.label(format!("Buffered: {} / {} | Total RX: {} | Evicted: {}",state.packet_buffer.len(),BLE_PACKET_BUFFER_CAPACITY,state.packets,state.packet_buffer_evicted));
    ui.separator();
    let pause_id=egui::Id::unique("history_paused_buffer");
    let auto_id=egui::Id::unique("history_auto_scroll");
    let mut frozen=ui.data_mut(|d|d.get_temp::<HistorySnapshot>(pause_id)).and_then(|v|v.0);
    let mut auto_scroll=ui.data_mut(|d|d.get_temp::<bool>(auto_id).unwrap_or(true));
    ui.horizontal(|ui| {
        if frozen.is_some() {
            if ui.button("Resume").clicked(){frozen=None;}
        }else if ui.button("Pause").clicked(){frozen=Some(std::sync::Arc::new(state.packet_buffer.clone()));}
        ui.checkbox(&mut auto_scroll,"Auto Scroll");
        if frozen.is_some(){ui.colored_label(egui::Color32::YELLOW,"PAUSED - capture continues");}else{ui.colored_label(egui::Color32::LIGHT_GREEN,"LIVE");}
    });
    let records=frozen.as_deref().unwrap_or(&state.packet_buffer);
    ui.label(format!("Displayed records: {}",records.len()));
    ui.data_mut(|d| {d.insert_temp(auto_id,auto_scroll);d.insert_temp(pause_id,HistorySnapshot(frozen.clone()));});

    let mut search=ui.data_mut(|d|d.get_temp::<String>(egui::Id::unique("history_search")).unwrap_or_default());
    let mut channel=ui.data_mut(|d|d.get_temp::<u8>(egui::Id::unique("history_channel")).unwrap_or(0));
    let mut pdu=ui.data_mut(|d|d.get_temp::<String>(egui::Id::unique("history_pdu")).unwrap_or_default());
    let mut min_rssi=ui.data_mut(|d|d.get_temp::<i16>(egui::Id::unique("history_rssi")).unwrap_or(-110));
    ui.horizontal_wrapped(|ui| {
        ui.label("MAC:");
        ui.add(egui::TextEdit::singleline(&mut search).hint_text("MAC address").desired_width(170.0));
        egui::ComboBox::from_id_salt("history_channel_combo").selected_text(if channel==0{"All channels".into()}else{format!("CH{}",channel)}).show_ui(ui,|ui| {
            ui.selectable_value(&mut channel,0,"All channels");
            for ch in [37u8,38,39]{ui.selectable_value(&mut channel,ch,format!("CH{}",ch));}
        });
        egui::ComboBox::from_id_salt("history_pdu_combo").selected_text(if pdu.is_empty(){"All PDU types"}else{&pdu}).show_ui(ui,|ui| {
            ui.selectable_value(&mut pdu,String::new(),"All PDU types");
            for kind in ["ADV_IND","ADV_DIRECT_IND","ADV_NONCONN_IND","SCAN_REQ","SCAN_RSP","CONNECT_IND","ADV_SCAN_IND","ADV_EXT_IND"]{ui.selectable_value(&mut pdu,kind.to_string(),kind);}
        });
        ui.label("Min RSSI:");
        ui.add(egui::Slider::new(&mut min_rssi,-110..=-20).suffix(" dBm"));
        if ui.button("Reset filters").clicked(){search.clear();channel=0;pdu.clear();min_rssi=-110;}
    });
    ui.data_mut(|d| {
        d.insert_temp(egui::Id::unique("history_search"),search.clone());
        d.insert_temp(egui::Id::unique("history_channel"),channel);
        d.insert_temp(egui::Id::unique("history_pdu"),pdu.clone());
        d.insert_temp(egui::Id::unique("history_rssi"),min_rssi);
    });
    let filtered=matching_indices(records,&search,channel,&pdu,min_rssi);
    ui.label(format!("Matching packets: {} / {}",filtered.len(),records.len()));
    ui.separator();
    let selection_id=egui::Id::unique("history_selected_packet");
    let mut selected=ui.data_mut(|d|d.get_temp::<cc2540_spectrum::ble::BleDecodedPacket>(selection_id));
    ui.horizontal(|ui| {
        if let Some(p)=&selected {
            ui.colored_label(egui::Color32::LIGHT_BLUE,format!("Selected frame: {} | {} | CH{} | {} dBm",p.packet.frame_id,p.header.pdu_type.name(),p.packet.channel,p.packet.rssi_dbm));
            if ui.button("Clear selection").clicked(){selected=None;}
        }else{ui.label("Click a Frame ID to select a packet.");}
    });
    egui::Panel::right("packet_history_inspector").resizable(true).default_size(350.0).min_size(280.0).show(ui,|ui| {
        ui.heading("Packet Inspector");
        ui.separator();
        egui::ScrollArea::vertical().id_salt("packet_inspector_scroll").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).auto_shrink([false,false]).show(ui,|ui| {
            if let Some(p)=&selected {
                ui.strong("Addresses");
                for (label,address) in [("Advertiser",p.addresses.advertiser),("Scanner",p.addresses.scanner),("Initiator",p.addresses.initiator),("Target",p.addresses.target)] {
                    if let Some(a)=address {ui.label(format!("{}: {}",label,a));ui.label(format!("{:?}",a.address_type));}
                }
                ui.separator();
                crate::ble_gui::show_raw_packet(ui,p);
                ui.separator();
                ui.strong("Advertising Data");
                if let Some(n)=&p.local_name {ui.label(format!("Local Name: {}",n.name));}
                if let Some(f)=&p.flags {ui.label(format!("Flags: 0x{:02X}",f.raw));}
                if let Some(v)=p.tx_power_dbm {ui.label(format!("TX Power: {} dBm",v));}
                if let Some(v)=p.appearance {ui.label(format!("Appearance: 0x{:04X}",v));}
                if let Some(v)=p.advertising_interval_ms(){ui.label(format!("Advertising Interval: {:.3} ms",v));}
                for m in &p.manufacturers {
                    ui.separator();ui.strong("Manufacturer Data (Bluetooth Company ID)");
                    ui.label(format!("0x{:04X} - {}",m.company_id,cc2540_spectrum::ble::company_name(m.company_id).unwrap_or("Unknown company")));
                    ui.monospace(history_hex(&m.data));
                }
                for list in &p.uuid_lists {
                    ui.separator();ui.strong(if list.solicitation{"Solicitation UUIDs"}else{"Service UUIDs"});
                    for uuid in &list.uuids {ui.label(format!("{} {}",uuid,uuid.service_name().unwrap_or("")));}
                }
                for v in &p.service_data {
                    ui.separator();ui.strong("Service Data");ui.label(format!("{} {}",v.uuid,v.uuid.service_name().unwrap_or("")));ui.monospace(history_hex(&v.data));
                }
                ui.separator();ui.strong("AD Structures");
                if let Some(ad)=&p.advertising {
                    for a in &ad.structures {ui.label(format!("Offset {} | 0x{:02X} | {}",a.offset,a.ad_type,a.type_name()));ui.monospace(history_hex(&a.data));}
                    if let Some(offset)=ad.malformed_offset {ui.colored_label(egui::Color32::LIGHT_RED,format!("Malformed AD at offset {}",offset));}
                }else{ui.label("No advertising data");}
            }else{ui.label("Select a Frame ID in the packet table.");}
        });
    });
    let widths=[65.0,75.0,145.0,135.0,55.0,75.0,55.0,55.0];
    let headers=["Frame ID","Time (s)","MAC Address","PDU Type","Channel","RSSI","Length","CRC24"];
    let row_height=22.0;
    let origin=records.front().map(|r|r.monotonic_time);
    egui::ScrollArea::horizontal().id_salt("packet_history_horizontal").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_width(ui.available_width()).auto_shrink([false,false]).show(ui,|ui| {
        ui.set_min_width(widths.iter().sum::<f32>()+ui.spacing().item_spacing.x*7.0+20.0);
        ui.horizontal(|ui| {
            for (i,label) in headers.iter().enumerate(){ui.add_sized([widths[i],row_height],egui::Label::new(egui::RichText::new(*label).strong()));}
        });
        ui.separator();
        let scroll=egui::ScrollArea::vertical().id_salt("packet_history_rows").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height(ui.available_height()).auto_shrink([false,false]).stick_to_bottom(auto_scroll && frozen.is_none()); let scroll=if auto_scroll && frozen.is_none(){scroll.vertical_scroll_offset((filtered.len() as f32*(row_height+ui.spacing().item_spacing.y)-ui.available_height()+ui.spacing().item_spacing.y).max(0.0))}else{scroll}; scroll.show_rows(ui,row_height,filtered.len(),|ui,range| {
            for index in range {
                let r=&records[filtered[index]];
                let p=&r.decoded;
                let elapsed=origin.map_or(0.0,|t|r.monotonic_time.saturating_duration_since(t).as_secs_f64());
                let values=[p.packet.frame_id.to_string(),format!("{:.3}",elapsed),p.transmitter().map_or("-".into(),|a|a.to_string()),p.header.pdu_type.name().into(),p.packet.channel.to_string(),format!("{} dBm",p.packet.rssi_dbm),p.header.payload_length.to_string(),if p.crc_valid{"OK".into()}else{"BAD".into()}];
                ui.horizontal(|ui| {
                    for (i,value) in values.iter().enumerate(){
                        let color=match i {5 if p.packet.rssi_dbm>=-55=>egui::Color32::LIGHT_GREEN,5 if p.packet.rssi_dbm>=-75=>egui::Color32::YELLOW,5=>egui::Color32::LIGHT_RED,7 if p.crc_valid=>egui::Color32::LIGHT_GREEN,7=>egui::Color32::LIGHT_RED,_=>ui.visuals().text_color()};
                        if i==0 {
                            let active=selected.as_ref().is_some_and(|v|v.packet.frame_id==p.packet.frame_id);
                            if ui.add_sized([widths[i],row_height],egui::Button::selectable(active,egui::RichText::new(value).monospace())).clicked(){selected=Some(p.clone());}
                        }else{
                            ui.add_sized([widths[i],row_height],egui::Label::new(egui::RichText::new(value).monospace().color(color)).truncate());
                        }
                    }
                });
            }
        });
    });
    ui.data_mut(|d| {if let Some(p)=selected{d.insert_temp(selection_id,p);}else{d.remove::<cc2540_spectrum::ble::BleDecodedPacket>(selection_id);}});
}
fn history_hex(data:&[u8])->String {data.iter().map(|b|format!("{:02X}",b)).collect::<Vec<_>>().join(" ")}

pub fn reset_session(ui:&egui::Ui){ui.data_mut(|d|{d.insert_temp(egui::Id::unique("history_paused_buffer"),HistorySnapshot(None));d.remove::<cc2540_spectrum::ble::BleDecodedPacket>(egui::Id::unique("history_selected_packet"));});}

fn matching_indices(records:&std::collections::VecDeque<cc2540_spectrum::ble_worker::BlePacketRecord>,search:&str,channel:u8,pdu:&str,min_rssi:i16)->Vec<usize> {
    let needle=search.trim().to_ascii_uppercase().replace(":","").replace("-","");
    records.iter().enumerate().filter_map(|(i,r)| {
        let p=&r.decoded;
        if channel!=0 && p.packet.channel!=channel{return None;}
        if !pdu.is_empty() && p.header.pdu_type.name()!=pdu{return None;}
        if min_rssi!=-110 && p.packet.rssi_dbm<min_rssi{return None;}
        if !needle.is_empty() && !p.transmitter().is_some_and(|a|a.to_string().to_ascii_uppercase().replace(":","").contains(&needle)){return None;}
        Some(i)
    }).collect()

}
pub fn export_records(ui:&egui::Ui,state:&BleWorkerState,filtered_only:bool,copy:bool)->(usize,Vec<cc2540_spectrum::ble_worker::BlePacketRecord>) {
    let frozen=ui.data_mut(|d|d.get_temp::<HistorySnapshot>(egui::Id::unique("history_paused_buffer"))).and_then(|v|v.0);
    let records=frozen.as_deref().unwrap_or(&state.packet_buffer);
    if !filtered_only{return (records.len(),if copy{records.iter().cloned().collect()}else{Vec::new()});}
    let search=ui.data_mut(|d|d.get_temp::<String>(egui::Id::unique("history_search")).unwrap_or_default());
    let channel=ui.data_mut(|d|d.get_temp::<u8>(egui::Id::unique("history_channel")).unwrap_or(0));
    let pdu=ui.data_mut(|d|d.get_temp::<String>(egui::Id::unique("history_pdu")).unwrap_or_default());
    let min_rssi=ui.data_mut(|d|d.get_temp::<i16>(egui::Id::unique("history_rssi")).unwrap_or(-110));
    let indices=matching_indices(records,&search,channel,&pdu,min_rssi);
    (indices.len(),if copy{indices.iter().map(|&i|records[i].clone()).collect()}else{Vec::new()})
}
