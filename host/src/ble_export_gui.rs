use std::fs::File;
use std::io::{self,BufWriter};
use std::time::Instant;
use cc2540_spectrum::ble_worker::BlePacketRecord;
use cc2540_spectrum::ble_devices::BleDeviceDatabase;
use cc2540_spectrum::ble_export::{write_pcap,write_packets_csv,write_devices_csv};

fn save_export<F>(name:&str,extension:&str,description:&str,write:F)->Result<Option<String>,String>
where F:FnOnce(&mut BufWriter<File>)->io::Result<usize> {
    let Some(path)=rfd::FileDialog::new().set_title("Export BLE data").set_file_name(name).add_filter(description,&[extension]).save_file() else{return Ok(None);};
    let file=File::create(&path).map_err(|e|e.to_string())?;
    let mut writer=BufWriter::new(file);
    let count=write(&mut writer).map_err(|e|e.to_string())?;
    Ok(Some(format!("Exported {} records: {}",count,path.display())))
}

pub fn export_pcap(records:&[BlePacketRecord])->Result<Option<String>,String>{
    save_export("ble_capture.pcap","pcap","Wireshark PCAP",|w|write_pcap(w,records.iter()))
}

pub fn export_packets_csv(records:&[BlePacketRecord])->Result<Option<String>,String>{
    save_export("ble_packets.csv","csv","CSV document",|w|write_packets_csv(w,records.iter()))
}

pub fn export_devices_csv(database:&BleDeviceDatabase,now:Instant)->Result<Option<String>,String>{
    save_export("ble_devices.csv","csv","CSV document",|w|write_devices_csv(w,database,now))
}
