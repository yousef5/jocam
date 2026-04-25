use crate::dahua::{ConnectionResult, DahuaClient, Recording};
use crate::device::{self, Channel, Device, NewDevice, UpdateDevice};
use crate::go2rtc::{self, Go2RtcStatus};
use crate::stream_server;
use crate::xml_import;

#[tauri::command]
pub fn get_devices() -> Vec<Device> {
    device::load_devices()
}

#[tauri::command]
pub fn cmd_add_device(device: NewDevice) -> Result<Device, String> {
    let d = device::add_device(device)?;
    regenerate_go2rtc_config();
    Ok(d)
}

#[tauri::command]
pub fn cmd_update_device(id: String, update: UpdateDevice) -> Result<Device, String> {
    let d = device::update_device(&id, update)?;
    regenerate_go2rtc_config();
    Ok(d)
}

#[tauri::command]
pub fn cmd_delete_device(id: String) -> Result<bool, String> {
    let result = device::delete_device(&id)?;
    regenerate_go2rtc_config();
    Ok(result)
}

#[tauri::command]
pub async fn cmd_test_connection(
    ip: String,
    _port: u16,
    username: String,
    password: String,
) -> Result<ConnectionResult, String> {
    let client = DahuaClient::from_credentials(&ip, &username, &password);
    Ok(client.test_connection().await)
}

#[tauri::command]
pub async fn cmd_detect_channels(device_id: String) -> Result<Vec<Channel>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    let channels = client.detect_channels().await?;
    device::update_device(
        &device_id,
        UpdateDevice {
            name: None,
            ip: None,
            port: None,
            username: None,
            password: None,
            channels: Some(channels.clone()),
        },
    )?;
    regenerate_go2rtc_config();
    Ok(channels)
}

#[tauri::command]
pub fn cmd_import_xml(path: String, password: String) -> Result<Vec<Device>, String> {
    let devices = xml_import::import_xml(&path, &password)?;
    regenerate_go2rtc_config();
    Ok(devices)
}

#[tauri::command]
pub async fn cmd_get_go2rtc_status() -> Result<Go2RtcStatus, String> {
    go2rtc::get_status().await
}

#[tauri::command]
pub async fn cmd_restart_go2rtc() -> Result<bool, String> {
    go2rtc::restart_container().await
}

#[tauri::command]
pub async fn cmd_start_go2rtc() -> Result<bool, String> {
    go2rtc::start_container().await
}

#[tauri::command]
pub async fn cmd_ptz_control(
    device_id: String,
    channel: u32,
    action: String,
    speed: u8,
) -> Result<bool, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    client.ptz_control(channel, &action, speed).await
}

#[tauri::command]
pub async fn cmd_ptz_stop(
    device_id: String,
    channel: u32,
    action: String,
) -> Result<bool, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    client.ptz_stop(channel, &action).await
}

#[tauri::command]
pub async fn cmd_snapshot(device_id: String, channel: u32) -> Result<Vec<u8>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    client.snapshot(channel).await
}

#[tauri::command]
pub async fn cmd_search_recordings(
    device_id: String,
    channel: u32,
    start: String,
    end: String,
) -> Result<Vec<Recording>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    client.search_recordings(channel, &start, &end).await
}

#[tauri::command]
pub fn cmd_start_stream(app: tauri::AppHandle, stream_name: String) -> Result<(), String> {
    stream_server::start_stream(&app, &stream_name)
}

#[tauri::command]
pub fn cmd_stop_stream(stream_name: String) -> Result<(), String> {
    stream_server::stop_stream(&stream_name);
    Ok(())
}

#[tauri::command]
pub fn cmd_start_playback(
    app: tauri::AppHandle,
    playback_id: String,
    device_id: String,
    channel: u32,
    start_time: String,
    end_time: String,
) -> Result<(), String> {
    stream_server::start_playback(&app, &playback_id, &device_id, channel, &start_time, &end_time)
}

#[tauri::command]
pub fn cmd_stop_playback(playback_id: String) -> Result<(), String> {
    stream_server::stop_stream(&playback_id);
    Ok(())
}

#[tauri::command]
pub async fn cmd_download_clip(
    device_id: String,
    file_path: String,
    start_offset: f64,
    duration: f64,
) -> Result<Vec<u8>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    tokio::task::spawn_blocking(move || {
        client.download_clip(&file_path, start_offset, duration)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

fn regenerate_go2rtc_config() {
    let devices = device::load_devices();
    if let Err(e) = go2rtc::generate_config(&devices) {
        eprintln!("Failed to regenerate go2rtc config: {}", e);
    }
}
