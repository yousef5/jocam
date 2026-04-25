use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub number: u32,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub channels: Vec<Channel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDevice {
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDevice {
    pub name: Option<String>,
    pub ip: Option<String>,
    pub port: Option<u16>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub channels: Option<Vec<Channel>>,
}

fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("jocam");
    fs::create_dir_all(&dir).ok();
    dir
}

fn devices_path() -> PathBuf {
    config_dir().join("devices.json")
}

pub fn load_devices() -> Vec<Device> {
    let path = devices_path();
    if !path.exists() {
        return Vec::new();
    }
    let data = fs::read_to_string(&path).unwrap_or_default();
    serde_json::from_str(&data).unwrap_or_default()
}

pub fn save_devices(devices: &[Device]) -> Result<(), String> {
    let path = devices_path();
    let data = serde_json::to_string_pretty(devices).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())
}

pub fn add_device(new: NewDevice) -> Result<Device, String> {
    let mut devices = load_devices();
    let device = Device {
        id: Uuid::new_v4().to_string(),
        name: new.name,
        ip: new.ip,
        port: new.port,
        username: new.username,
        password: new.password,
        channels: Vec::new(),
    };
    devices.push(device.clone());
    save_devices(&devices)?;
    Ok(device)
}

pub fn update_device(id: &str, update: UpdateDevice) -> Result<Device, String> {
    let mut devices = load_devices();
    let device = devices
        .iter_mut()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("Device {} not found", id))?;

    if let Some(name) = update.name { device.name = name; }
    if let Some(ip) = update.ip { device.ip = ip; }
    if let Some(port) = update.port { device.port = port; }
    if let Some(username) = update.username { device.username = username; }
    if let Some(password) = update.password { device.password = password; }
    if let Some(channels) = update.channels { device.channels = channels; }

    let updated = device.clone();
    save_devices(&devices)?;
    Ok(updated)
}

pub fn delete_device(id: &str) -> Result<bool, String> {
    let mut devices = load_devices();
    let len_before = devices.len();
    devices.retain(|d| d.id != id);
    if devices.len() == len_before { return Ok(false); }
    save_devices(&devices)?;
    Ok(true)
}

pub fn get_device(id: &str) -> Option<Device> {
    load_devices().into_iter().find(|d| d.id == id)
}
