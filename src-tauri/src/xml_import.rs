use crate::device::{Device, NewDevice, add_device};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;

pub fn import_xml(path: &str, default_password: &str) -> Result<Vec<Device>, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("Failed to read XML: {}", e))?;
    let mut reader = Reader::from_str(&content);
    let mut devices = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e)) if e.name().as_ref() == b"Device" => {
                let mut name = String::new();
                let mut domain = String::new();
                let mut port: u16 = 37777;
                let mut username = String::new();

                for attr in e.attributes().flatten() {
                    let value = String::from_utf8_lossy(&attr.value).to_string();
                    match attr.key.as_ref() {
                        b"name" => name = value,
                        b"domain" => domain = value,
                        b"port" => port = value.parse().unwrap_or(37777),
                        b"username" => username = value,
                        _ => {}
                    }
                }

                if !domain.is_empty() {
                    let new = NewDevice {
                        name: if name.is_empty() { domain.clone() } else { name },
                        ip: domain,
                        port,
                        username: if username.is_empty() { "admin".into() } else { username },
                        password: default_password.to_string(),
                    };
                    match add_device(new) {
                        Ok(device) => devices.push(device),
                        Err(e) => eprintln!("Failed to add device: {}", e),
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {}", e)),
            _ => {}
        }
    }

    Ok(devices)
}
