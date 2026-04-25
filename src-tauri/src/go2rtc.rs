use crate::device::Device;
use bollard::container::{Config, CreateContainerOptions, ListContainersOptions, StartContainerOptions, StopContainerOptions};
use bollard::models::{HostConfig, Mount, MountTypeEnum};
use bollard::Docker;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use futures_util::StreamExt;

const CONTAINER_NAME: &str = "jocam-go2rtc";
const IMAGE: &str = "alexxit/go2rtc:latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Go2RtcStatus {
    pub running: bool,
    pub container_exists: bool,
    pub stream_count: usize,
}

fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("jocam");
    fs::create_dir_all(&dir).ok();
    dir
}

pub fn generate_config(devices: &[Device]) -> Result<String, String> {
    // Allow WebSocket connections from any origin (needed for Tauri webview)
    let mut yaml = String::from("api:\n  origin: \"*\"\n\nstreams:\n");

    for device in devices {
        let encoded_pass = urlencoding::encode(&device.password);
        for ch in &device.channels {
            if !ch.enabled { continue; }
            let stream_name = format!(
                "{}_ch{}",
                device.name.to_lowercase().replace(' ', "_").replace(['(', ')', '+'], ""),
                ch.number
            );
            yaml.push_str(&format!(
                "  {}: rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=0\n",
                stream_name, device.username, encoded_pass, device.ip, ch.number
            ));
            yaml.push_str(&format!(
                "  {}_sub: rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=1\n",
                stream_name, device.username, encoded_pass, device.ip, ch.number
            ));
        }
    }

    let config_path = config_dir().join("go2rtc.yaml");
    fs::write(&config_path, &yaml).map_err(|e| e.to_string())?;
    Ok(config_path.to_string_lossy().to_string())
}

pub async fn get_status() -> Result<Go2RtcStatus, String> {
    let docker = Docker::connect_with_local_defaults().map_err(|e| e.to_string())?;
    let mut filters = HashMap::new();
    filters.insert("name".to_string(), vec![CONTAINER_NAME.to_string()]);

    let containers = docker
        .list_containers(Some(ListContainersOptions { all: true, filters, ..Default::default() }))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(container) = containers.first() {
        let running = container.state.as_deref() == Some("running");
        let config_path = config_dir().join("go2rtc.yaml");
        let stream_count = if config_path.exists() {
            let content = fs::read_to_string(&config_path).unwrap_or_default();
            content.lines().filter(|l| l.starts_with("  ") && !l.contains("_sub:")).count()
        } else { 0 };
        Ok(Go2RtcStatus { running, container_exists: true, stream_count })
    } else {
        Ok(Go2RtcStatus { running: false, container_exists: false, stream_count: 0 })
    }
}

pub async fn start_container() -> Result<bool, String> {
    let docker = Docker::connect_with_local_defaults().map_err(|e| e.to_string())?;
    let config_path = config_dir().join("go2rtc.yaml");

    if !config_path.exists() {
        return Err("go2rtc.yaml not found. Add devices and detect channels first.".into());
    }

    let status = get_status().await?;
    if status.running { return Ok(true); }

    if status.container_exists {
        docker.start_container(CONTAINER_NAME, None::<StartContainerOptions<String>>)
            .await.map_err(|e| e.to_string())?;
        return Ok(true);
    }

    // Pull image
    let _ = docker.create_image(
        Some(bollard::image::CreateImageOptions { from_image: IMAGE, ..Default::default() }),
        None, None,
    ).collect::<Vec<_>>().await;

    let host_config = HostConfig {
        network_mode: Some("host".to_string()),
        mounts: Some(vec![Mount {
            target: Some("/config/go2rtc.yaml".to_string()),
            source: Some(config_path.to_string_lossy().to_string()),
            typ: Some(MountTypeEnum::BIND),
            read_only: Some(true),
            ..Default::default()
        }]),
        restart_policy: Some(bollard::models::RestartPolicy {
            name: Some(bollard::models::RestartPolicyNameEnum::UNLESS_STOPPED),
            ..Default::default()
        }),
        ..Default::default()
    };

    docker.create_container(
        Some(CreateContainerOptions { name: CONTAINER_NAME, ..Default::default() }),
        Config { image: Some(IMAGE.to_string()), host_config: Some(host_config), ..Default::default() },
    ).await.map_err(|e| e.to_string())?;

    docker.start_container(CONTAINER_NAME, None::<StartContainerOptions<String>>)
        .await.map_err(|e| e.to_string())?;
    Ok(true)
}

pub async fn stop_container() -> Result<bool, String> {
    let docker = Docker::connect_with_local_defaults().map_err(|e| e.to_string())?;
    docker.stop_container(CONTAINER_NAME, Some(StopContainerOptions { t: 5 }))
        .await.map_err(|e| e.to_string())?;
    Ok(true)
}

pub async fn restart_container() -> Result<bool, String> {
    let _ = stop_container().await;
    start_container().await
}
