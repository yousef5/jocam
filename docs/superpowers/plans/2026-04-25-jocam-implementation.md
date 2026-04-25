# JoCam Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Tauri desktop app for viewing and managing Dahua DVR/NVR devices with live grid, PTZ control, playback, and device management.

**Architecture:** Tauri 2 (Rust backend) + Svelte 5 (TypeScript frontend). go2rtc runs in Docker to convert RTSP streams to WebRTC for browser playback. Rust backend handles device config, Dahua HTTP API calls, and Docker container management.

**Tech Stack:** Tauri 2, Svelte 5, TypeScript, Rust, go2rtc (Docker), WebRTC, Dahua HTTP API

**Spec:** `docs/superpowers/specs/2026-04-25-jocam-design.md`

---

## File Structure

### Rust Backend (`src-tauri/src/`)
| File | Responsibility |
|------|---------------|
| `main.rs` | Entry point |
| `lib.rs` | Tauri setup, register commands, app state |
| `device.rs` | Device struct, JSON persistence, CRUD operations |
| `xml_import.rs` | Parse SmartPSS device.xml format |
| `go2rtc.rs` | Generate go2rtc.yaml config, manage Docker container via bollard |
| `dahua.rs` | Dahua HTTP API client (digest auth, channel detect, PTZ, snapshots, recording search) |
| `commands.rs` | All `#[tauri::command]` handlers |

### Frontend (`src/lib/`)
| File | Responsibility |
|------|---------------|
| `App.svelte` | App shell — sidebar + routed content area |
| `app.css` | Global styles, CSS variables, dark theme |
| `lib/types.ts` | TypeScript interfaces matching Rust structs |
| `lib/api.ts` | Tauri `invoke()` wrappers |
| `lib/stores.ts` | Svelte stores for devices and app state |
| `lib/Sidebar.svelte` | Navigation sidebar (Live View, Playback, Devices) |
| `lib/LiveView.svelte` | Camera grid with layout selector and pagination |
| `lib/CameraTile.svelte` | Single camera tile (WebRTC stream + overlay) |
| `lib/WebRtcPlayer.svelte` | WebRTC player connecting to go2rtc |
| `lib/FullscreenView.svelte` | Full-screen camera with PTZ overlay |
| `lib/PtzControls.svelte` | PTZ directional pad + zoom/focus/iris |
| `lib/DeviceManager.svelte` | Device table with status indicators |
| `lib/DeviceForm.svelte` | Add/edit device modal form |
| `lib/PlaybackView.svelte` | Playback screen with channel tree + player |
| `lib/Timeline.svelte` | Recording timeline bar |

---

## Task 1: Scaffold Tauri + Svelte Project

**Files:**
- Create: `package.json`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`
- Create: `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs`
- Create: `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- Create: `src/main.ts`, `src/App.svelte`, `src/app.css`

- [ ] **Step 1: Create Tauri + Svelte project**

```bash
cd /mnt/joe-data/Coding/jocam
npm create tauri-app@latest . -- --template svelte-ts --manager npm
```

Select: Svelte, TypeScript, npm.

If the directory is not empty, move the docs folder out temporarily:

```bash
mv docs /tmp/jocam-docs
npm create tauri-app@latest . -- --template svelte-ts --manager npm
mv /tmp/jocam-docs docs
```

- [ ] **Step 2: Install frontend dependencies**

```bash
cd /mnt/joe-data/Coding/jocam
npm install
```

- [ ] **Step 3: Add Rust dependencies to Cargo.toml**

Edit `src-tauri/Cargo.toml`, add to `[dependencies]`:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", features = ["json"] }
digest-auth = "0.3"
uuid = { version = "1", features = ["v4", "serde"] }
quick-xml = { version = "0.37", features = ["serialize"] }
tokio = { version = "1", features = ["full"] }
bollard = "0.18"
dirs = "6"
urlencoding = "2"
chrono = { version = "0.4", features = ["serde"] }
```

- [ ] **Step 4: Add Tauri permissions for shell and HTTP**

Edit `src-tauri/capabilities/default.json` to add required permissions:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "JoCam default capabilities",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:default",
    "core:window:allow-set-fullscreen",
    "dialog:default",
    "dialog:allow-open",
    "fs:default"
  ]
}
```

- [ ] **Step 5: Configure Tauri app metadata**

Edit `src-tauri/tauri.conf.json`:
- Set `productName` to `"JoCam"`
- Set `identifier` to `"com.jocam.app"`
- Set `title` to `"JoCam - DVR/NVR Viewer"`
- Set window `width` to `1400`, `height` to `900`
- Set `decorations` to `true`

- [ ] **Step 6: Verify scaffold builds**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri build -- --debug 2>&1 | tail -20
```

If build succeeds, the app binary is in `src-tauri/target/debug/`.

Alternative quick check (just compile Rust):

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo check
```

- [ ] **Step 7: Commit scaffold**

```bash
cd /mnt/joe-data/Coding/jocam
git add -A
git commit -m "feat: scaffold Tauri + Svelte 5 project with dependencies"
```

---

## Task 2: Rust Device Storage

**Files:**
- Create: `src-tauri/src/device.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write device.rs with structs and CRUD**

Create `src-tauri/src/device.rs`:

```rust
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

    if let Some(name) = update.name {
        device.name = name;
    }
    if let Some(ip) = update.ip {
        device.ip = ip;
    }
    if let Some(port) = update.port {
        device.port = port;
    }
    if let Some(username) = update.username {
        device.username = username;
    }
    if let Some(password) = update.password {
        device.password = password;
    }
    if let Some(channels) = update.channels {
        device.channels = channels;
    }

    let updated = device.clone();
    save_devices(&devices)?;
    Ok(updated)
}

pub fn delete_device(id: &str) -> Result<bool, String> {
    let mut devices = load_devices();
    let len_before = devices.len();
    devices.retain(|d| d.id != id);
    if devices.len() == len_before {
        return Ok(false);
    }
    save_devices(&devices)?;
    Ok(true)
}

pub fn get_device(id: &str) -> Option<Device> {
    load_devices().into_iter().find(|d| d.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn setup_test_dir() {
        let dir = env::temp_dir().join("jocam-test");
        fs::create_dir_all(&dir).ok();
        env::set_var("XDG_CONFIG_HOME", &dir);
    }

    #[test]
    fn test_add_and_load_device() {
        setup_test_dir();
        let new = NewDevice {
            name: "test-dvr".into(),
            ip: "10.10.1.100".into(),
            port: 37777,
            username: "admin".into(),
            password: "pass".into(),
        };
        let device = add_device(new).unwrap();
        assert_eq!(device.name, "test-dvr");
        assert!(!device.id.is_empty());

        let devices = load_devices();
        assert!(devices.iter().any(|d| d.name == "test-dvr"));
    }

    #[test]
    fn test_update_device() {
        setup_test_dir();
        let new = NewDevice {
            name: "before".into(),
            ip: "1.2.3.4".into(),
            port: 37777,
            username: "admin".into(),
            password: "pass".into(),
        };
        let device = add_device(new).unwrap();
        let updated = update_device(
            &device.id,
            UpdateDevice {
                name: Some("after".into()),
                ip: None,
                port: None,
                username: None,
                password: None,
                channels: None,
            },
        )
        .unwrap();
        assert_eq!(updated.name, "after");
    }

    #[test]
    fn test_delete_device() {
        setup_test_dir();
        let new = NewDevice {
            name: "to-delete".into(),
            ip: "1.2.3.4".into(),
            port: 37777,
            username: "admin".into(),
            password: "pass".into(),
        };
        let device = add_device(new).unwrap();
        let deleted = delete_device(&device.id).unwrap();
        assert!(deleted);
        assert!(get_device(&device.id).is_none());
    }
}
```

- [ ] **Step 2: Register module in lib.rs**

Add to `src-tauri/src/lib.rs`:

```rust
mod device;
```

- [ ] **Step 3: Run tests**

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo test device::tests -- --test-threads=1
```

Expected: All 3 tests pass.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src-tauri/src/device.rs src-tauri/src/lib.rs
git commit -m "feat: add device storage with CRUD and JSON persistence"
```

---

## Task 3: XML Import

**Files:**
- Create: `src-tauri/src/xml_import.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write xml_import.rs**

Create `src-tauri/src/xml_import.rs`:

```rust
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::io::Write;

    #[test]
    fn test_import_xml() {
        let dir = env::temp_dir().join("jocam-xml-test");
        std::fs::create_dir_all(&dir).ok();
        env::set_var("XDG_CONFIG_HOME", &dir);

        let xml_path = dir.join("test_devices.xml");
        let mut f = fs::File::create(&xml_path).unwrap();
        write!(
            f,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<DeviceManager version="2.0">
    <Device name="test1" domain="10.10.1.100" port="37777" username="admin" password="encrypted" protocol="1" connect="0" />
    <Device name="test2" domain="10.10.1.101" port="37777" username="it" password="encrypted" protocol="1" connect="0" />
</DeviceManager>"#
        )
        .unwrap();

        let devices = import_xml(xml_path.to_str().unwrap(), "mypassword").unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "test1");
        assert_eq!(devices[0].ip, "10.10.1.100");
        assert_eq!(devices[0].password, "mypassword");
        assert_eq!(devices[1].name, "test2");
        assert_eq!(devices[1].username, "it");
    }
}
```

- [ ] **Step 2: Register module**

Add to `src-tauri/src/lib.rs`:

```rust
mod xml_import;
```

- [ ] **Step 3: Run tests**

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo test xml_import::tests
```

Expected: test passes.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src-tauri/src/xml_import.rs src-tauri/src/lib.rs
git commit -m "feat: add SmartPSS XML device import"
```

---

## Task 4: go2rtc Config Generation & Docker Management

**Files:**
- Create: `src-tauri/src/go2rtc.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write go2rtc.rs**

Create `src-tauri/src/go2rtc.rs`:

```rust
use crate::device::Device;
use bollard::container::{Config, CreateContainerOptions, ListContainersOptions, StartContainerOptions, StopContainerOptions};
use bollard::models::{HostConfig, Mount, MountTypeEnum};
use bollard::Docker;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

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
    let mut yaml = String::from("streams:\n");

    for device in devices {
        let encoded_pass = urlencoding::encode(&device.password);
        for ch in &device.channels {
            if !ch.enabled {
                continue;
            }
            let stream_name = format!(
                "{}_ch{}",
                device.name.to_lowercase().replace(' ', "_").replace(['(', ')', '+'], ""),
                ch.number
            );
            let rtsp_url = format!(
                "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=0",
                device.username, encoded_pass, device.ip, ch.number
            );
            let rtsp_sub = format!(
                "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=1",
                device.username, encoded_pass, device.ip, ch.number
            );
            yaml.push_str(&format!("  {}: {}\n", stream_name, rtsp_url));
            yaml.push_str(&format!("  {}_sub: {}\n", stream_name, rtsp_sub));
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
        .list_containers(Some(ListContainersOptions {
            all: true,
            filters,
            ..Default::default()
        }))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(container) = containers.first() {
        let running = container.state.as_deref() == Some("running");
        let config_path = config_dir().join("go2rtc.yaml");
        let stream_count = if config_path.exists() {
            let content = fs::read_to_string(&config_path).unwrap_or_default();
            content.lines().filter(|l| l.starts_with("  ") && !l.contains("_sub:")).count()
        } else {
            0
        };
        Ok(Go2RtcStatus {
            running,
            container_exists: true,
            stream_count,
        })
    } else {
        Ok(Go2RtcStatus {
            running: false,
            container_exists: false,
            stream_count: 0,
        })
    }
}

pub async fn start_container() -> Result<bool, String> {
    let docker = Docker::connect_with_local_defaults().map_err(|e| e.to_string())?;
    let config_path = config_dir().join("go2rtc.yaml");

    if !config_path.exists() {
        return Err("go2rtc.yaml not found. Add devices and detect channels first.".into());
    }

    let status = get_status().await?;

    if status.running {
        return Ok(true);
    }

    if status.container_exists {
        docker
            .start_container(CONTAINER_NAME, None::<StartContainerOptions<String>>)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(true);
    }

    // Pull image if needed (ignore error if already present)
    let _ = docker
        .create_image(
            Some(bollard::image::CreateImageOptions {
                from_image: IMAGE,
                ..Default::default()
            }),
            None,
            None,
        )
        .collect::<Vec<_>>()
        .await;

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

    let config = Config {
        image: Some(IMAGE.to_string()),
        host_config: Some(host_config),
        ..Default::default()
    };

    docker
        .create_container(
            Some(CreateContainerOptions {
                name: CONTAINER_NAME,
                ..Default::default()
            }),
            config,
        )
        .await
        .map_err(|e| e.to_string())?;

    docker
        .start_container(CONTAINER_NAME, None::<StartContainerOptions<String>>)
        .await
        .map_err(|e| e.to_string())?;

    Ok(true)
}

pub async fn stop_container() -> Result<bool, String> {
    let docker = Docker::connect_with_local_defaults().map_err(|e| e.to_string())?;

    docker
        .stop_container(CONTAINER_NAME, Some(StopContainerOptions { t: 5 }))
        .await
        .map_err(|e| e.to_string())?;

    Ok(true)
}

pub async fn restart_container() -> Result<bool, String> {
    let _ = stop_container().await;
    start_container().await
}

// Need this import for .collect() on stream
use futures_util::StreamExt;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Channel, Device};

    #[test]
    fn test_generate_config() {
        let devices = vec![Device {
            id: "1".into(),
            name: "maktab".into(),
            ip: "10.10.1.100".into(),
            port: 37777,
            username: "admin".into(),
            password: "Joe4Lolo@@".into(),
            channels: vec![
                Channel { number: 1, name: "Ch 1".into(), enabled: true },
                Channel { number: 2, name: "Ch 2".into(), enabled: true },
                Channel { number: 3, name: "Ch 3".into(), enabled: false },
            ],
        }];

        let yaml = generate_config(&devices).unwrap();
        let content = fs::read_to_string(&yaml).unwrap();
        assert!(content.contains("maktab_ch1:"));
        assert!(content.contains("maktab_ch2:"));
        assert!(!content.contains("maktab_ch3:")); // disabled
        assert!(content.contains("Joe4Lolo%40%40")); // URL-encoded @
    }
}
```

- [ ] **Step 2: Add futures-util dependency**

Add to `src-tauri/Cargo.toml` `[dependencies]`:

```toml
futures-util = "0.3"
```

- [ ] **Step 3: Register module**

Add to `src-tauri/src/lib.rs`:

```rust
mod go2rtc;
```

- [ ] **Step 4: Run tests**

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo test go2rtc::tests
```

Expected: test passes.

- [ ] **Step 5: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src-tauri/src/go2rtc.rs src-tauri/src/lib.rs src-tauri/Cargo.toml
git commit -m "feat: add go2rtc config generation and Docker container management"
```

---

## Task 5: Dahua HTTP API Client

**Files:**
- Create: `src-tauri/src/dahua.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write dahua.rs**

Create `src-tauri/src/dahua.rs`:

```rust
use crate::device::{Channel, Device};
use chrono::NaiveDateTime;
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub file_path: String,
    pub channel: u32,
    pub start_time: String,
    pub end_time: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionResult {
    pub success: bool,
    pub message: String,
    pub channel_count: Option<u32>,
}

pub struct DahuaClient {
    client: Client,
    ip: String,
    username: String,
    password: String,
}

impl DahuaClient {
    pub fn new(device: &Device) -> Self {
        Self {
            client: Client::new(),
            ip: device.ip.clone(),
            username: device.username.clone(),
            password: device.password.clone(),
        }
    }

    pub fn from_credentials(ip: &str, username: &str, password: &str) -> Self {
        Self {
            client: Client::new(),
            ip: ip.to_string(),
            username: username.to_string(),
            password: password.to_string(),
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}", self.ip)
    }

    async fn digest_get(&self, path: &str) -> Result<String, String> {
        let url = format!("{}{}", self.base_url(), path);

        // First request to get WWW-Authenticate challenge
        let resp = self.client.get(&url).send().await.map_err(|e| e.to_string())?;

        if resp.status() == 200 {
            return resp.text().await.map_err(|e| e.to_string());
        }

        if resp.status() != 401 {
            return Err(format!("Unexpected status: {}", resp.status()));
        }

        let www_auth = resp
            .headers()
            .get("www-authenticate")
            .ok_or("No WWW-Authenticate header")?
            .to_str()
            .map_err(|e| e.to_string())?
            .to_string();

        let context = digest_auth::AuthContext::new(&self.username, &self.password, &url);
        let mut prompt = digest_auth::parse(&www_auth).map_err(|e| e.to_string())?;
        let answer = prompt.respond(&context).map_err(|e| e.to_string())?;

        let resp = self
            .client
            .get(&url)
            .header("Authorization", answer.to_header_string())
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status() != 200 {
            return Err(format!("Auth failed: {}", resp.status()));
        }

        resp.text().await.map_err(|e| e.to_string())
    }

    pub async fn test_connection(&self) -> ConnectionResult {
        match self
            .digest_get("/cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum")
            .await
        {
            Ok(body) => {
                let count = parse_key_value(&body, "table.MaxVideoInputNum")
                    .and_then(|v| v.parse::<u32>().ok());
                ConnectionResult {
                    success: true,
                    message: "Connected successfully".into(),
                    channel_count: count,
                }
            }
            Err(e) => ConnectionResult {
                success: false,
                message: e,
                channel_count: None,
            },
        }
    }

    pub async fn detect_channels(&self) -> Result<Vec<Channel>, String> {
        let body = self
            .digest_get("/cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum")
            .await?;

        let max = parse_key_value(&body, "table.MaxVideoInputNum")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(1);

        let channels: Vec<Channel> = (1..=max)
            .map(|n| Channel {
                number: n,
                name: format!("Channel {}", n),
                enabled: true,
            })
            .collect();

        Ok(channels)
    }

    pub async fn ptz_control(
        &self,
        channel: u32,
        action: &str,
        speed: u8,
    ) -> Result<bool, String> {
        let path = format!(
            "/cgi-bin/ptz.cgi?action=start&channel={}&code={}&arg1=0&arg2={}&arg3=0",
            channel, action, speed
        );
        self.digest_get(&path).await?;
        Ok(true)
    }

    pub async fn ptz_stop(&self, channel: u32, action: &str) -> Result<bool, String> {
        let path = format!(
            "/cgi-bin/ptz.cgi?action=stop&channel={}&code={}&arg1=0&arg2=0&arg3=0",
            channel, action
        );
        self.digest_get(&path).await?;
        Ok(true)
    }

    pub async fn snapshot(&self, channel: u32) -> Result<Vec<u8>, String> {
        let url = format!("{}/cgi-bin/snapshot.cgi?channel={}", self.base_url(), channel);

        let resp = self.client.get(&url).send().await.map_err(|e| e.to_string())?;

        if resp.status() == 200 {
            return resp.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string());
        }

        if resp.status() != 401 {
            return Err(format!("Unexpected status: {}", resp.status()));
        }

        let www_auth = resp
            .headers()
            .get("www-authenticate")
            .ok_or("No WWW-Authenticate header")?
            .to_str()
            .map_err(|e| e.to_string())?
            .to_string();

        let context = digest_auth::AuthContext::new(&self.username, &self.password, &url);
        let mut prompt = digest_auth::parse(&www_auth).map_err(|e| e.to_string())?;
        let answer = prompt.respond(&context).map_err(|e| e.to_string())?;

        let resp = self
            .client
            .get(&url)
            .header("Authorization", answer.to_header_string())
            .send()
            .await
            .map_err(|e| e.to_string())?;

        resp.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string())
    }

    pub async fn search_recordings(
        &self,
        channel: u32,
        start: &str,
        end: &str,
    ) -> Result<Vec<Recording>, String> {
        // Create search session
        let body = self
            .digest_get("/cgi-bin/mediaFileFind.cgi?action=factory.create")
            .await?;
        let object_id = parse_key_value(&body, "result")
            .ok_or("Failed to create search session")?;

        // Start search
        let path = format!(
            "/cgi-bin/mediaFileFind.cgi?action=findFile&object={}&condition.Channel={}&condition.StartTime={}&condition.EndTime={}&condition.Types[0]=dav&condition.Flag[0]=Event&condition.Flag[1]=Manual",
            object_id, channel, start, end
        );
        self.digest_get(&path).await?;

        // Collect results
        let mut recordings = Vec::new();
        loop {
            let path = format!(
                "/cgi-bin/mediaFileFind.cgi?action=findNextFile&object={}&count=100",
                object_id
            );
            let body = self.digest_get(&path).await?;

            if body.contains("found=0") {
                break;
            }

            let count = parse_key_value(&body, "found")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);

            for i in 0..count {
                let file_path = parse_key_value(&body, &format!("items[{}].FilePath", i))
                    .unwrap_or_default();
                let start_time = parse_key_value(&body, &format!("items[{}].StartTime", i))
                    .unwrap_or_default();
                let end_time = parse_key_value(&body, &format!("items[{}].EndTime", i))
                    .unwrap_or_default();
                let size = parse_key_value(&body, &format!("items[{}].Length", i))
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);

                if !file_path.is_empty() {
                    recordings.push(Recording {
                        file_path,
                        channel,
                        start_time,
                        end_time,
                        size,
                    });
                }
            }

            if count < 100 {
                break;
            }
        }

        // Close session
        let _ = self
            .digest_get(&format!(
                "/cgi-bin/mediaFileFind.cgi?action=close&object={}",
                object_id
            ))
            .await;

        Ok(recordings)
    }
}

fn parse_key_value(body: &str, key: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            if let Some(value) = rest.strip_prefix('=') {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_key_value() {
        let body = "table.MaxVideoInputNum=16\ntable.MaxVideoOutputNum=1\n";
        assert_eq!(
            parse_key_value(body, "table.MaxVideoInputNum"),
            Some("16".into())
        );
        assert_eq!(
            parse_key_value(body, "table.MaxVideoOutputNum"),
            Some("1".into())
        );
        assert_eq!(parse_key_value(body, "nonexistent"), None);
    }

    #[test]
    fn test_parse_search_result() {
        let body = "found=2\nitems[0].FilePath=/mnt/dvr/2026-04-25/ch01.dav\nitems[0].StartTime=2026-04-25 10:00:00\nitems[0].EndTime=2026-04-25 11:00:00\nitems[0].Length=1024000\nitems[1].FilePath=/mnt/dvr/2026-04-25/ch01_2.dav\nitems[1].StartTime=2026-04-25 11:00:00\nitems[1].EndTime=2026-04-25 12:00:00\nitems[1].Length=2048000\n";

        assert_eq!(parse_key_value(body, "found"), Some("2".into()));
        assert_eq!(
            parse_key_value(body, "items[0].FilePath"),
            Some("/mnt/dvr/2026-04-25/ch01.dav".into())
        );
        assert_eq!(
            parse_key_value(body, "items[1].Length"),
            Some("2048000".into())
        );
    }
}
```

- [ ] **Step 2: Register module**

Add to `src-tauri/src/lib.rs`:

```rust
mod dahua;
```

- [ ] **Step 3: Run tests**

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo test dahua::tests
```

Expected: Both tests pass.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src-tauri/src/dahua.rs src-tauri/src/lib.rs
git commit -m "feat: add Dahua HTTP API client with digest auth, PTZ, snapshots, recording search"
```

---

## Task 6: Tauri IPC Commands

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write commands.rs**

Create `src-tauri/src/commands.rs`:

```rust
use crate::dahua::{ConnectionResult, DahuaClient, Recording};
use crate::device::{self, Channel, Device, NewDevice, UpdateDevice};
use crate::go2rtc::{self, Go2RtcStatus};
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
    port: u16,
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
pub async fn cmd_ptz_stop(device_id: String, channel: u32, action: String) -> Result<bool, String> {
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

fn regenerate_go2rtc_config() {
    let devices = device::load_devices();
    if let Err(e) = go2rtc::generate_config(&devices) {
        eprintln!("Failed to regenerate go2rtc config: {}", e);
    }
}
```

- [ ] **Step 2: Update lib.rs to register all commands**

Replace `src-tauri/src/lib.rs` content:

```rust
mod commands;
mod dahua;
mod device;
mod go2rtc;
mod xml_import;

use commands::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_devices,
            cmd_add_device,
            cmd_update_device,
            cmd_delete_device,
            cmd_test_connection,
            cmd_detect_channels,
            cmd_import_xml,
            cmd_get_go2rtc_status,
            cmd_restart_go2rtc,
            cmd_start_go2rtc,
            cmd_ptz_control,
            cmd_ptz_stop,
            cmd_snapshot,
            cmd_search_recordings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: Verify compilation**

```bash
cd /mnt/joe-data/Coding/jocam/src-tauri
cargo check
```

Expected: compiles without errors.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: add Tauri IPC command handlers"
```

---

## Task 7: Frontend Types, API Wrappers & Stores

**Files:**
- Create: `src/lib/types.ts`
- Create: `src/lib/api.ts`
- Create: `src/lib/stores.ts`

- [ ] **Step 1: Write types.ts**

Create `src/lib/types.ts`:

```typescript
export interface Channel {
  number: number;
  name: string;
  enabled: boolean;
}

export interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
  channels: Channel[];
}

export interface NewDevice {
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
}

export interface UpdateDevice {
  name?: string;
  ip?: string;
  port?: number;
  username?: string;
  password?: string;
  channels?: Channel[];
}

export interface ConnectionResult {
  success: boolean;
  message: string;
  channel_count: number | null;
}

export interface Go2RtcStatus {
  running: boolean;
  container_exists: boolean;
  stream_count: number;
}

export interface Recording {
  file_path: string;
  channel: number;
  start_time: string;
  end_time: string;
  size: number;
}

export type View = "live" | "playback" | "devices";

export type GridLayout = "2x2" | "3x3" | "4x4";

export interface CameraStream {
  device: Device;
  channel: Channel;
  streamName: string;
}
```

- [ ] **Step 2: Write api.ts**

Create `src/lib/api.ts`:

```typescript
import { invoke } from "@tauri-apps/api/core";
import type {
  Device,
  NewDevice,
  UpdateDevice,
  ConnectionResult,
  Channel,
  Go2RtcStatus,
  Recording,
} from "./types";

export async function getDevices(): Promise<Device[]> {
  return invoke("get_devices");
}

export async function addDevice(device: NewDevice): Promise<Device> {
  return invoke("cmd_add_device", { device });
}

export async function updateDevice(
  id: string,
  update: UpdateDevice
): Promise<Device> {
  return invoke("cmd_update_device", { id, update });
}

export async function deleteDevice(id: string): Promise<boolean> {
  return invoke("cmd_delete_device", { id });
}

export async function testConnection(
  ip: string,
  port: number,
  username: string,
  password: string
): Promise<ConnectionResult> {
  return invoke("cmd_test_connection", { ip, port, username, password });
}

export async function detectChannels(deviceId: string): Promise<Channel[]> {
  return invoke("cmd_detect_channels", { deviceId });
}

export async function importXml(
  path: string,
  password: string
): Promise<Device[]> {
  return invoke("cmd_import_xml", { path, password });
}

export async function getGo2RtcStatus(): Promise<Go2RtcStatus> {
  return invoke("cmd_get_go2rtc_status");
}

export async function restartGo2Rtc(): Promise<boolean> {
  return invoke("cmd_restart_go2rtc");
}

export async function startGo2Rtc(): Promise<boolean> {
  return invoke("cmd_start_go2rtc");
}

export async function ptzControl(
  deviceId: string,
  channel: number,
  action: string,
  speed: number
): Promise<boolean> {
  return invoke("cmd_ptz_control", { deviceId, channel, action, speed });
}

export async function ptzStop(
  deviceId: string,
  channel: number,
  action: string
): Promise<boolean> {
  return invoke("cmd_ptz_stop", { deviceId, channel, action });
}

export async function snapshot(
  deviceId: string,
  channel: number
): Promise<number[]> {
  return invoke("cmd_snapshot", { deviceId, channel });
}

export async function searchRecordings(
  deviceId: string,
  channel: number,
  start: string,
  end: string
): Promise<Recording[]> {
  return invoke("cmd_search_recordings", { deviceId, channel, start, end });
}
```

- [ ] **Step 3: Write stores.ts**

Create `src/lib/stores.ts`:

```typescript
import { writable, derived } from "svelte/store";
import type { Device, View, GridLayout, CameraStream } from "./types";

export const devices = writable<Device[]>([]);
export const currentView = writable<View>("live");
export const gridLayout = writable<GridLayout>("3x3");
export const currentPage = writable(0);
export const selectedDeviceFilter = writable<string | null>(null);

export const allStreams = derived(
  [devices, selectedDeviceFilter],
  ([$devices, $filter]) => {
    const streams: CameraStream[] = [];
    for (const device of $devices) {
      if ($filter && device.id !== $filter) continue;
      for (const channel of device.channels) {
        if (!channel.enabled) continue;
        const streamName = `${device.name
          .toLowerCase()
          .replace(/ /g, "_")
          .replace(/[()+ ]/g, "")}_ch${channel.number}`;
        streams.push({ device, channel, streamName });
      }
    }
    return streams;
  }
);

export const gridSize = derived(gridLayout, ($layout) => {
  const [cols] = $layout.split("x").map(Number);
  return cols * cols;
});

export const pagedStreams = derived(
  [allStreams, gridSize, currentPage],
  ([$streams, $size, $page]) => {
    const start = $page * $size;
    return $streams.slice(start, start + $size);
  }
);

export const totalPages = derived(
  [allStreams, gridSize],
  ([$streams, $size]) => Math.max(1, Math.ceil($streams.length / $size))
);
```

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/types.ts src/lib/api.ts src/lib/stores.ts
git commit -m "feat: add frontend types, API wrappers, and Svelte stores"
```

---

## Task 8: App Shell — Dark Theme, Sidebar & Routing

**Files:**
- Modify: `src/app.css`
- Create: `src/lib/Sidebar.svelte`
- Modify: `src/App.svelte`
- Modify: `src/main.ts`

- [ ] **Step 1: Write global dark theme CSS**

Replace `src/app.css`:

```css
:root {
  --bg-primary: #1a1a2e;
  --bg-secondary: #16213e;
  --bg-surface: #1e2a45;
  --bg-hover: #253555;
  --text-primary: #e0e0e0;
  --text-secondary: #a0a0b0;
  --text-muted: #6a6a7a;
  --accent: #4fc3f7;
  --accent-hover: #29b6f6;
  --danger: #ef5350;
  --success: #66bb6a;
  --warning: #ffa726;
  --border: #2a3a5a;
  --sidebar-width: 60px;
  --sidebar-expanded: 200px;
  --radius: 8px;
  --radius-sm: 4px;
}

* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

html, body {
  height: 100%;
  width: 100%;
  overflow: hidden;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  font-size: 14px;
  color: var(--text-primary);
  background: var(--bg-primary);
}

#app {
  display: flex;
  height: 100vh;
  width: 100vw;
}

button {
  cursor: pointer;
  border: none;
  background: var(--bg-surface);
  color: var(--text-primary);
  padding: 8px 16px;
  border-radius: var(--radius-sm);
  font-size: 13px;
  transition: background 0.15s;
}

button:hover {
  background: var(--bg-hover);
}

button.primary {
  background: var(--accent);
  color: #111;
}

button.primary:hover {
  background: var(--accent-hover);
}

button.danger {
  background: var(--danger);
  color: #fff;
}

input, select {
  background: var(--bg-secondary);
  border: 1px solid var(--border);
  color: var(--text-primary);
  padding: 8px 12px;
  border-radius: var(--radius-sm);
  font-size: 13px;
  outline: none;
}

input:focus, select:focus {
  border-color: var(--accent);
}

table {
  width: 100%;
  border-collapse: collapse;
}

th, td {
  padding: 10px 12px;
  text-align: left;
  border-bottom: 1px solid var(--border);
}

th {
  color: var(--text-secondary);
  font-weight: 600;
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

tr:hover {
  background: var(--bg-hover);
}

::-webkit-scrollbar {
  width: 6px;
  height: 6px;
}

::-webkit-scrollbar-track {
  background: var(--bg-primary);
}

::-webkit-scrollbar-thumb {
  background: var(--border);
  border-radius: 3px;
}
```

- [ ] **Step 2: Write Sidebar.svelte**

Create `src/lib/Sidebar.svelte`:

```svelte
<script lang="ts">
  import { currentView } from "./stores";
  import type { View } from "./types";

  const navItems: { view: View; icon: string; label: string }[] = [
    { view: "live", icon: "&#x25A3;", label: "Live View" },
    { view: "playback", icon: "&#x25B6;", label: "Playback" },
    { view: "devices", icon: "&#x2699;", label: "Devices" },
  ];

  function navigate(view: View) {
    $currentView = view;
  }
</script>

<nav class="sidebar">
  <div class="logo">JC</div>
  {#each navItems as item}
    <button
      class="nav-item"
      class:active={$currentView === item.view}
      on:click={() => navigate(item.view)}
      title={item.label}
    >
      <span class="icon">{@html item.icon}</span>
      <span class="label">{item.label}</span>
    </button>
  {/each}
</nav>

<style>
  .sidebar {
    width: var(--sidebar-width);
    background: var(--bg-secondary);
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 12px 0;
    gap: 4px;
    border-right: 1px solid var(--border);
    transition: width 0.2s;
    overflow: hidden;
    flex-shrink: 0;
  }

  .sidebar:hover {
    width: var(--sidebar-expanded);
  }

  .logo {
    font-size: 20px;
    font-weight: 800;
    color: var(--accent);
    margin-bottom: 20px;
    padding: 8px;
    letter-spacing: 1px;
  }

  .nav-item {
    width: calc(100% - 12px);
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    margin: 0 6px;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-secondary);
    font-size: 14px;
    transition: all 0.15s;
    white-space: nowrap;
  }

  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: var(--bg-surface);
    color: var(--accent);
  }

  .icon {
    font-size: 18px;
    min-width: 24px;
    text-align: center;
  }

  .label {
    opacity: 0;
    transition: opacity 0.15s;
  }

  .sidebar:hover .label {
    opacity: 1;
  }
</style>
```

- [ ] **Step 3: Write App.svelte**

Replace `src/App.svelte`:

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { currentView, devices } from "./lib/stores";
  import { getDevices } from "./lib/api";
  import Sidebar from "./lib/Sidebar.svelte";
  import LiveView from "./lib/LiveView.svelte";
  import PlaybackView from "./lib/PlaybackView.svelte";
  import DeviceManager from "./lib/DeviceManager.svelte";

  onMount(async () => {
    try {
      $devices = await getDevices();
    } catch (e) {
      console.error("Failed to load devices:", e);
    }
  });
</script>

<Sidebar />
<main class="content">
  {#if $currentView === "live"}
    <LiveView />
  {:else if $currentView === "playback"}
    <PlaybackView />
  {:else if $currentView === "devices"}
    <DeviceManager />
  {/if}
</main>

<style>
  .content {
    flex: 1;
    overflow: auto;
    padding: 16px;
  }
</style>
```

- [ ] **Step 4: Create placeholder view components**

Create placeholder files so the app compiles. These will be fully implemented in later tasks.

Create `src/lib/LiveView.svelte`:

```svelte
<div class="placeholder">
  <h2>Live View</h2>
  <p>Camera grid coming soon...</p>
</div>

<style>
  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--text-muted);
  }
</style>
```

Create `src/lib/PlaybackView.svelte`:

```svelte
<div class="placeholder">
  <h2>Playback</h2>
  <p>Recording playback coming soon...</p>
</div>

<style>
  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--text-muted);
  }
</style>
```

Create `src/lib/DeviceManager.svelte`:

```svelte
<div class="placeholder">
  <h2>Devices</h2>
  <p>Device management coming soon...</p>
</div>

<style>
  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--text-muted);
  }
</style>
```

- [ ] **Step 5: Verify the app builds and runs**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri dev
```

Expected: App opens with dark sidebar on the left, placeholder content in center.

- [ ] **Step 6: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/app.css src/App.svelte src/lib/Sidebar.svelte src/lib/LiveView.svelte src/lib/PlaybackView.svelte src/lib/DeviceManager.svelte
git commit -m "feat: add app shell with dark theme, sidebar navigation, and view routing"
```

---

## Task 9: Device Manager UI

**Files:**
- Rewrite: `src/lib/DeviceManager.svelte`
- Create: `src/lib/DeviceForm.svelte`

- [ ] **Step 1: Write DeviceForm.svelte**

Create `src/lib/DeviceForm.svelte`:

```svelte
<script lang="ts">
  import type { NewDevice } from "./types";
  import { createEventDispatcher } from "svelte";

  export let initial: Partial<NewDevice> = {};
  export let mode: "add" | "edit" = "add";

  const dispatch = createEventDispatcher<{ submit: NewDevice; cancel: void }>();

  let name = initial.name ?? "";
  let ip = initial.ip ?? "";
  let port = initial.port ?? 37777;
  let username = initial.username ?? "admin";
  let password = initial.password ?? "";

  function handleSubmit() {
    if (!name || !ip || !password) return;
    dispatch("submit", { name, ip, port, username, password });
  }
</script>

<div class="overlay" on:click={() => dispatch("cancel")} on:keydown={() => {}}>
  <div class="modal" on:click|stopPropagation on:keydown|stopPropagation>
    <h3>{mode === "add" ? "Add Device" : "Edit Device"}</h3>
    <form on:submit|preventDefault={handleSubmit}>
      <label>
        Name
        <input bind:value={name} placeholder="e.g. maktab" required />
      </label>
      <label>
        IP Address
        <input bind:value={ip} placeholder="e.g. 10.10.1.100" required />
      </label>
      <label>
        Port
        <input type="number" bind:value={port} />
      </label>
      <label>
        Username
        <input bind:value={username} />
      </label>
      <label>
        Password
        <input type="password" bind:value={password} required />
      </label>
      <div class="actions">
        <button type="button" on:click={() => dispatch("cancel")}>Cancel</button>
        <button type="submit" class="primary">
          {mode === "add" ? "Add Device" : "Save Changes"}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .modal {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 24px;
    min-width: 400px;
  }

  h3 {
    margin-bottom: 16px;
    color: var(--accent);
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
</style>
```

- [ ] **Step 2: Write DeviceManager.svelte**

Replace `src/lib/DeviceManager.svelte`:

```svelte
<script lang="ts">
  import { devices } from "./stores";
  import * as api from "./api";
  import type { Device, NewDevice, ConnectionResult } from "./types";
  import DeviceForm from "./DeviceForm.svelte";

  let showForm = false;
  let editingDevice: Device | null = null;
  let testing: Record<string, string> = {};
  let detecting: Record<string, boolean> = {};
  let importPassword = "";
  let showImportDialog = false;

  async function handleAdd(e: CustomEvent<NewDevice>) {
    try {
      await api.addDevice(e.detail);
      $devices = await api.getDevices();
      showForm = false;
    } catch (err) {
      alert("Failed to add device: " + err);
    }
  }

  async function handleEdit(e: CustomEvent<NewDevice>) {
    if (!editingDevice) return;
    try {
      await api.updateDevice(editingDevice.id, e.detail);
      $devices = await api.getDevices();
      editingDevice = null;
    } catch (err) {
      alert("Failed to update device: " + err);
    }
  }

  async function handleDelete(device: Device) {
    if (!confirm(`Delete "${device.name}"?`)) return;
    try {
      await api.deleteDevice(device.id);
      $devices = await api.getDevices();
    } catch (err) {
      alert("Failed to delete: " + err);
    }
  }

  async function handleTest(device: Device) {
    testing[device.id] = "testing...";
    testing = testing;
    try {
      const result = await api.testConnection(
        device.ip,
        device.port,
        device.username,
        device.password
      );
      testing[device.id] = result.success
        ? `OK (${result.channel_count ?? "?"} ch)`
        : result.message;
    } catch (err) {
      testing[device.id] = "Error: " + err;
    }
    testing = testing;
  }

  async function handleDetect(device: Device) {
    detecting[device.id] = true;
    detecting = detecting;
    try {
      const channels = await api.detectChannels(device.id);
      $devices = await api.getDevices();
    } catch (err) {
      alert("Failed to detect channels: " + err);
    }
    detecting[device.id] = false;
    detecting = detecting;
  }

  async function handleImportXml() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      filters: [{ name: "XML", extensions: ["xml"] }],
    });
    if (!selected) return;
    showImportDialog = true;
  }

  async function doImport() {
    if (!importPassword) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        filters: [{ name: "XML", extensions: ["xml"] }],
      });
      if (!selected) return;
      await api.importXml(selected as string, importPassword);
      $devices = await api.getDevices();
      showImportDialog = false;
      importPassword = "";
    } catch (err) {
      alert("Import failed: " + err);
    }
  }

  let go2rtcStatus = "";

  async function handleStartGo2Rtc() {
    go2rtcStatus = "Starting...";
    try {
      await api.startGo2Rtc();
      go2rtcStatus = "Running";
    } catch (err) {
      go2rtcStatus = "Error: " + err;
    }
  }

  async function handleRestartGo2Rtc() {
    go2rtcStatus = "Restarting...";
    try {
      await api.restartGo2Rtc();
      go2rtcStatus = "Running";
    } catch (err) {
      go2rtcStatus = "Error: " + err;
    }
  }
</script>

<div class="device-manager">
  <div class="header">
    <h2>Devices</h2>
    <div class="header-actions">
      <button on:click={handleImportXml}>Import XML</button>
      <button on:click={() => (showForm = true)} class="primary">Add Device</button>
      <span class="separator">|</span>
      <button on:click={handleStartGo2Rtc}>Start go2rtc</button>
      <button on:click={handleRestartGo2Rtc}>Restart go2rtc</button>
      {#if go2rtcStatus}
        <span class="status-text">{go2rtcStatus}</span>
      {/if}
    </div>
  </div>

  <table>
    <thead>
      <tr>
        <th>Name</th>
        <th>IP</th>
        <th>Port</th>
        <th>User</th>
        <th>Channels</th>
        <th>Status</th>
        <th>Actions</th>
      </tr>
    </thead>
    <tbody>
      {#each $devices as device}
        <tr>
          <td>{device.name}</td>
          <td>{device.ip}</td>
          <td>{device.port}</td>
          <td>{device.username}</td>
          <td>{device.channels.length || "-"}</td>
          <td>
            <span class="status" class:ok={testing[device.id]?.startsWith("OK")}>
              {testing[device.id] ?? "-"}
            </span>
          </td>
          <td class="actions-cell">
            <button on:click={() => handleTest(device)}>Test</button>
            <button on:click={() => handleDetect(device)} disabled={detecting[device.id]}>
              {detecting[device.id] ? "..." : "Detect Ch"}
            </button>
            <button on:click={() => (editingDevice = device)}>Edit</button>
            <button class="danger" on:click={() => handleDelete(device)}>Delete</button>
          </td>
        </tr>
      {:else}
        <tr>
          <td colspan="7" class="empty">No devices. Add one or import from XML.</td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

{#if showForm}
  <DeviceForm mode="add" on:submit={handleAdd} on:cancel={() => (showForm = false)} />
{/if}

{#if editingDevice}
  <DeviceForm
    mode="edit"
    initial={editingDevice}
    on:submit={handleEdit}
    on:cancel={() => (editingDevice = null)}
  />
{/if}

{#if showImportDialog}
  <div class="overlay" on:click={() => (showImportDialog = false)} on:keydown={() => {}}>
    <div class="modal" on:click|stopPropagation on:keydown|stopPropagation>
      <h3>Import from XML</h3>
      <p>XML passwords are encrypted. Enter the actual password for all devices:</p>
      <input type="password" bind:value={importPassword} placeholder="Device password" />
      <div class="modal-actions">
        <button on:click={() => (showImportDialog = false)}>Cancel</button>
        <button class="primary" on:click={doImport}>Select XML & Import</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .device-manager {
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
  }

  h2 {
    font-size: 20px;
    font-weight: 600;
  }

  .header-actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .separator {
    color: var(--border);
  }

  .status-text {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .status {
    font-size: 12px;
    color: var(--text-muted);
  }

  .status.ok {
    color: var(--success);
  }

  .actions-cell {
    display: flex;
    gap: 4px;
  }

  .actions-cell button {
    padding: 4px 8px;
    font-size: 12px;
  }

  .empty {
    text-align: center;
    color: var(--text-muted);
    padding: 40px;
  }

  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .modal {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 24px;
    min-width: 400px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .modal h3 {
    color: var(--accent);
  }

  .modal p {
    font-size: 13px;
    color: var(--text-secondary);
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
```

- [ ] **Step 3: Install Tauri dialog plugin**

```bash
cd /mnt/joe-data/Coding/jocam
npm install @tauri-apps/plugin-dialog
cd src-tauri
cargo add tauri-plugin-dialog
```

Add to `src-tauri/src/lib.rs` in the builder chain:

```rust
.plugin(tauri_plugin_dialog::init())
```

Add to `src-tauri/capabilities/default.json` permissions array:

```json
"dialog:default",
"dialog:allow-open"
```

- [ ] **Step 4: Verify the app builds**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri dev
```

Expected: Devices tab shows empty table with Add Device and Import XML buttons.

- [ ] **Step 5: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/DeviceManager.svelte src/lib/DeviceForm.svelte src-tauri/
git commit -m "feat: add device manager UI with add, edit, delete, import, and go2rtc controls"
```

---

## Task 10: WebRTC Player Component

**Files:**
- Create: `src/lib/WebRtcPlayer.svelte`

- [ ] **Step 1: Write WebRtcPlayer.svelte**

Create `src/lib/WebRtcPlayer.svelte`:

```svelte
<script lang="ts">
  import { onMount, onDestroy } from "svelte";

  export let streamName: string;
  export let muted = true;

  let videoEl: HTMLVideoElement;
  let pc: RTCPeerConnection | null = null;
  let status: "connecting" | "connected" | "error" = "connecting";
  let errorMsg = "";

  const GO2RTC_URL = "http://localhost:1984";

  async function connect() {
    status = "connecting";
    errorMsg = "";

    try {
      pc = new RTCPeerConnection({
        iceServers: [{ urls: "stun:stun.l.google.com:19302" }],
      });

      pc.addTransceiver("video", { direction: "recvonly" });
      pc.addTransceiver("audio", { direction: "recvonly" });

      pc.ontrack = (event) => {
        if (videoEl && event.streams[0]) {
          videoEl.srcObject = event.streams[0];
          status = "connected";
        }
      };

      pc.oniceconnectionstatechange = () => {
        if (pc?.iceConnectionState === "failed" || pc?.iceConnectionState === "disconnected") {
          status = "error";
          errorMsg = "Connection lost";
        }
      };

      const offer = await pc.createOffer();
      await pc.setLocalDescription(offer);

      // Wait for ICE gathering to complete
      await new Promise<void>((resolve) => {
        if (pc!.iceGatheringState === "complete") return resolve();
        pc!.onicegatheringstatechange = () => {
          if (pc!.iceGatheringState === "complete") resolve();
        };
        // Timeout after 3 seconds
        setTimeout(resolve, 3000);
      });

      const resp = await fetch(
        `${GO2RTC_URL}/api/webrtc?src=${encodeURIComponent(streamName)}`,
        {
          method: "POST",
          headers: { "Content-Type": "application/sdp" },
          body: pc.localDescription!.sdp,
        }
      );

      if (!resp.ok) {
        throw new Error(`go2rtc returned ${resp.status}`);
      }

      const sdp = await resp.text();
      await pc.setRemoteDescription({ type: "answer", sdp });
    } catch (e: any) {
      status = "error";
      errorMsg = e.message || "Failed to connect";
      console.error(`WebRTC error for ${streamName}:`, e);
    }
  }

  function disconnect() {
    if (pc) {
      pc.close();
      pc = null;
    }
    if (videoEl) {
      videoEl.srcObject = null;
    }
  }

  function retry() {
    disconnect();
    connect();
  }

  onMount(() => {
    connect();
  });

  onDestroy(() => {
    disconnect();
  });

  // Reconnect when stream name changes
  $: if (streamName && videoEl) {
    disconnect();
    connect();
  }
</script>

<div class="player" class:error={status === "error"}>
  <video
    bind:this={videoEl}
    autoplay
    playsinline
    {muted}
    on:click
  ></video>

  {#if status === "connecting"}
    <div class="overlay-status">Connecting...</div>
  {:else if status === "error"}
    <div class="overlay-status error-overlay">
      <span>{errorMsg}</span>
      <button on:click|stopPropagation={retry}>Retry</button>
    </div>
  {/if}
</div>

<style>
  .player {
    position: relative;
    width: 100%;
    height: 100%;
    background: #000;
    overflow: hidden;
    border-radius: var(--radius-sm);
  }

  video {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .overlay-status {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.7);
    color: var(--text-secondary);
    font-size: 13px;
    gap: 8px;
  }

  .error-overlay {
    color: var(--danger);
  }

  .error-overlay button {
    font-size: 12px;
    padding: 4px 12px;
  }
</style>
```

- [ ] **Step 2: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/WebRtcPlayer.svelte
git commit -m "feat: add WebRTC player component connecting to go2rtc"
```

---

## Task 11: Live Camera Grid View

**Files:**
- Create: `src/lib/CameraTile.svelte`
- Rewrite: `src/lib/LiveView.svelte`

- [ ] **Step 1: Write CameraTile.svelte**

Create `src/lib/CameraTile.svelte`:

```svelte
<script lang="ts">
  import type { CameraStream } from "./types";
  import WebRtcPlayer from "./WebRtcPlayer.svelte";
  import { createEventDispatcher } from "svelte";

  export let stream: CameraStream;

  const dispatch = createEventDispatcher<{
    fullscreen: CameraStream;
    snapshot: CameraStream;
  }>();

  let showMenu = false;
  let useSub = false;

  $: activeStream = useSub ? stream.streamName + "_sub" : stream.streamName;

  function handleContextMenu(e: MouseEvent) {
    e.preventDefault();
    showMenu = !showMenu;
  }

  function handleClick() {
    dispatch("fullscreen", stream);
  }
</script>

<div class="tile" on:contextmenu={handleContextMenu}>
  <WebRtcPlayer streamName={activeStream} on:click={handleClick} />
  <div class="label">
    <span class="device-name">{stream.device.name}</span>
    <span class="channel-name">CH{stream.channel.number}</span>
  </div>

  {#if showMenu}
    <div class="context-menu">
      <button on:click={() => dispatch("snapshot", stream)}>Snapshot</button>
      <button on:click={() => { useSub = !useSub; showMenu = false; }}>
        {useSub ? "Main Stream" : "Sub Stream"}
      </button>
      <button on:click={() => { dispatch("fullscreen", stream); showMenu = false; }}>
        Full Screen
      </button>
    </div>
  {/if}
</div>

<style>
  .tile {
    position: relative;
    background: #000;
    border-radius: var(--radius);
    overflow: hidden;
    cursor: pointer;
  }

  .label {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    padding: 6px 10px;
    background: linear-gradient(transparent, rgba(0, 0, 0, 0.8));
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    pointer-events: none;
  }

  .device-name {
    color: #fff;
    font-weight: 500;
  }

  .channel-name {
    color: var(--text-secondary);
  }

  .context-menu {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 4px;
    display: flex;
    flex-direction: column;
    z-index: 10;
  }

  .context-menu button {
    text-align: left;
    padding: 8px 16px;
    font-size: 13px;
    border-radius: var(--radius-sm);
  }
</style>
```

- [ ] **Step 2: Write LiveView.svelte**

Replace `src/lib/LiveView.svelte`:

```svelte
<script lang="ts">
  import {
    gridLayout,
    pagedStreams,
    currentPage,
    totalPages,
    selectedDeviceFilter,
    devices,
    allStreams,
  } from "./stores";
  import type { CameraStream, GridLayout } from "./types";
  import CameraTile from "./CameraTile.svelte";
  import FullscreenView from "./FullscreenView.svelte";
  import * as api from "./api";

  let fullscreenStream: CameraStream | null = null;

  const layouts: GridLayout[] = ["2x2", "3x3", "4x4"];

  function handleFullscreen(e: CustomEvent<CameraStream>) {
    fullscreenStream = e.detail;
  }

  async function handleSnapshot(e: CustomEvent<CameraStream>) {
    try {
      const data = await api.snapshot(e.detail.device.id, e.detail.channel.number);
      const blob = new Blob([new Uint8Array(data)], { type: "image/jpeg" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${e.detail.streamName}_${Date.now()}.jpg`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      console.error("Snapshot failed:", err);
    }
  }

  $: cols = parseInt($gridLayout.split("x")[0]);
</script>

{#if fullscreenStream}
  <FullscreenView
    stream={fullscreenStream}
    on:close={() => (fullscreenStream = null)}
  />
{:else}
  <div class="live-view">
    <div class="toolbar">
      <div class="layout-selector">
        {#each layouts as layout}
          <button
            class:active={$gridLayout === layout}
            on:click={() => ($gridLayout = layout)}
          >
            {layout}
          </button>
        {/each}
      </div>

      <select bind:value={$selectedDeviceFilter}>
        <option value={null}>All Devices</option>
        {#each $devices as device}
          <option value={device.id}>{device.name}</option>
        {/each}
      </select>

      <div class="page-nav">
        <button disabled={$currentPage === 0} on:click={() => ($currentPage -= 1)}>
          &#x25C0;
        </button>
        <span>{$currentPage + 1} / {$totalPages}</span>
        <button
          disabled={$currentPage >= $totalPages - 1}
          on:click={() => ($currentPage += 1)}
        >
          &#x25B6;
        </button>
      </div>

      <span class="stream-count">{$allStreams.length} cameras</span>
    </div>

    <div class="grid" style="--cols: {cols}">
      {#each $pagedStreams as stream (stream.streamName)}
        <CameraTile
          {stream}
          on:fullscreen={handleFullscreen}
          on:snapshot={handleSnapshot}
        />
      {:else}
        <div class="empty">
          No cameras available. Add devices and detect channels first.
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .live-view {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .layout-selector {
    display: flex;
    gap: 2px;
    background: var(--bg-secondary);
    border-radius: var(--radius-sm);
    padding: 2px;
  }

  .layout-selector button {
    padding: 6px 12px;
    font-size: 12px;
    border-radius: var(--radius-sm);
  }

  .layout-selector button.active {
    background: var(--accent);
    color: #111;
  }

  .page-nav {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .page-nav button {
    padding: 4px 8px;
    font-size: 11px;
  }

  .stream-count {
    font-size: 12px;
    color: var(--text-muted);
  }

  .grid {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(var(--cols), 1fr);
    grid-template-rows: repeat(var(--cols), 1fr);
    gap: 4px;
    min-height: 0;
  }

  .empty {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    font-size: 16px;
  }
</style>
```

- [ ] **Step 3: Create placeholder FullscreenView.svelte**

Create `src/lib/FullscreenView.svelte`:

```svelte
<script lang="ts">
  import type { CameraStream } from "./types";
  import { createEventDispatcher } from "svelte";

  export let stream: CameraStream;

  const dispatch = createEventDispatcher<{ close: void }>();
</script>

<div class="fullscreen-placeholder">
  <button on:click={() => dispatch("close")}>Back</button>
  <p>Fullscreen view for {stream.device.name} CH{stream.channel.number}</p>
</div>

<style>
  .fullscreen-placeholder {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
  }
</style>
```

- [ ] **Step 4: Verify the app builds**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri dev
```

Expected: Live View shows grid with toolbar (layout selector, device filter, pagination). If devices with channels exist, camera tiles appear.

- [ ] **Step 5: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/CameraTile.svelte src/lib/LiveView.svelte src/lib/FullscreenView.svelte
git commit -m "feat: add live camera grid view with layout selector, filtering, and pagination"
```

---

## Task 12: Fullscreen View + PTZ Controls

**Files:**
- Create: `src/lib/PtzControls.svelte`
- Rewrite: `src/lib/FullscreenView.svelte`

- [ ] **Step 1: Write PtzControls.svelte**

Create `src/lib/PtzControls.svelte`:

```svelte
<script lang="ts">
  import * as api from "./api";

  export let deviceId: string;
  export let channel: number;

  let speed = 4;
  let activeAction: string | null = null;

  const directions = [
    { action: "LeftUp", label: "&#x2196;", row: 1, col: 1 },
    { action: "Up", label: "&#x2191;", row: 1, col: 2 },
    { action: "RightUp", label: "&#x2197;", row: 1, col: 3 },
    { action: "Left", label: "&#x2190;", row: 2, col: 1 },
    { action: "Right", label: "&#x2192;", row: 2, col: 3 },
    { action: "LeftDown", label: "&#x2199;", row: 3, col: 1 },
    { action: "Down", label: "&#x2193;", row: 3, col: 2 },
    { action: "RightDown", label: "&#x2198;", row: 3, col: 3 },
  ];

  const controls = [
    { action: "ZoomTele", label: "Zoom +" },
    { action: "ZoomWide", label: "Zoom -" },
    { action: "FocusNear", label: "Focus +" },
    { action: "FocusFar", label: "Focus -" },
    { action: "IrisLarge", label: "Iris +" },
    { action: "IrisSmall", label: "Iris -" },
  ];

  async function startMove(action: string) {
    activeAction = action;
    await api.ptzControl(deviceId, channel, action, speed);
  }

  async function stopMove() {
    if (activeAction) {
      await api.ptzStop(deviceId, channel, activeAction);
      activeAction = null;
    }
  }
</script>

<div class="ptz-panel">
  <div class="dpad">
    {#each directions as dir}
      <button
        class="dpad-btn"
        style="grid-row: {dir.row}; grid-column: {dir.col}"
        on:mousedown={() => startMove(dir.action)}
        on:mouseup={stopMove}
        on:mouseleave={stopMove}
      >
        {@html dir.label}
      </button>
    {/each}
    <div class="dpad-center" style="grid-row: 2; grid-column: 2"></div>
  </div>

  <div class="controls">
    {#each controls as ctrl}
      <button
        class="ctrl-btn"
        on:mousedown={() => startMove(ctrl.action)}
        on:mouseup={stopMove}
        on:mouseleave={stopMove}
      >
        {ctrl.label}
      </button>
    {/each}
  </div>

  <div class="speed">
    <label>
      Speed
      <input type="range" min="1" max="8" bind:value={speed} />
      <span>{speed}</span>
    </label>
  </div>
</div>

<style>
  .ptz-panel {
    position: absolute;
    bottom: 20px;
    right: 20px;
    background: rgba(22, 33, 62, 0.9);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    z-index: 10;
  }

  .dpad {
    display: grid;
    grid-template-columns: repeat(3, 40px);
    grid-template-rows: repeat(3, 40px);
    gap: 2px;
  }

  .dpad-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-surface);
    border-radius: var(--radius-sm);
    font-size: 16px;
    padding: 0;
    user-select: none;
  }

  .dpad-btn:active {
    background: var(--accent);
    color: #111;
  }

  .dpad-center {
    background: var(--bg-secondary);
    border-radius: 50%;
  }

  .controls {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }

  .ctrl-btn {
    padding: 6px;
    font-size: 11px;
    user-select: none;
  }

  .ctrl-btn:active {
    background: var(--accent);
    color: #111;
  }

  .speed {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .speed label {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .speed input[type="range"] {
    flex: 1;
    padding: 0;
    border: none;
    background: transparent;
  }
</style>
```

- [ ] **Step 2: Write FullscreenView.svelte**

Replace `src/lib/FullscreenView.svelte`:

```svelte
<script lang="ts">
  import type { CameraStream } from "./types";
  import { createEventDispatcher } from "svelte";
  import WebRtcPlayer from "./WebRtcPlayer.svelte";
  import PtzControls from "./PtzControls.svelte";
  import * as api from "./api";

  export let stream: CameraStream;

  const dispatch = createEventDispatcher<{ close: void }>();

  let useSub = false;
  let showPtz = true;

  $: activeStream = useSub ? stream.streamName + "_sub" : stream.streamName;

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      dispatch("close");
    }
  }

  async function handleSnapshot() {
    try {
      const data = await api.snapshot(stream.device.id, stream.channel.number);
      const blob = new Blob([new Uint8Array(data)], { type: "image/jpeg" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${stream.streamName}_${Date.now()}.jpg`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      console.error("Snapshot failed:", err);
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

<div class="fullscreen">
  <div class="top-bar">
    <button on:click={() => dispatch("close")}>&#x25C0; Back</button>
    <span class="title">{stream.device.name} - CH{stream.channel.number}</span>
    <div class="top-actions">
      <button on:click={handleSnapshot}>Snapshot</button>
      <button on:click={() => (useSub = !useSub)}>
        {useSub ? "Main" : "Sub"}
      </button>
      <button on:click={() => (showPtz = !showPtz)}>
        {showPtz ? "Hide PTZ" : "Show PTZ"}
      </button>
    </div>
  </div>

  <div class="video-area">
    <WebRtcPlayer streamName={activeStream} />
    {#if showPtz}
      <PtzControls deviceId={stream.device.id} channel={stream.channel.number} />
    {/if}
  </div>
</div>

<style>
  .fullscreen {
    position: fixed;
    inset: 0;
    background: #000;
    z-index: 50;
    display: flex;
    flex-direction: column;
  }

  .top-bar {
    display: flex;
    align-items: center;
    padding: 8px 16px;
    background: rgba(22, 33, 62, 0.9);
    gap: 16px;
    z-index: 51;
  }

  .title {
    font-size: 15px;
    font-weight: 500;
  }

  .top-actions {
    margin-left: auto;
    display: flex;
    gap: 6px;
  }

  .top-actions button {
    padding: 6px 12px;
    font-size: 12px;
  }

  .video-area {
    flex: 1;
    position: relative;
    min-height: 0;
  }
</style>
```

- [ ] **Step 3: Verify the app builds**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri dev
```

Expected: Clicking a camera tile in Live View opens fullscreen with PTZ controls. ESC returns to grid.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/PtzControls.svelte src/lib/FullscreenView.svelte
git commit -m "feat: add fullscreen camera view with PTZ directional pad and controls"
```

---

## Task 13: Playback — Recording Search, Timeline & Player

**Files:**
- Create: `src/lib/Timeline.svelte`
- Rewrite: `src/lib/PlaybackView.svelte`

- [ ] **Step 1: Write Timeline.svelte**

Create `src/lib/Timeline.svelte`:

```svelte
<script lang="ts">
  import type { Recording } from "./types";
  import { createEventDispatcher } from "svelte";

  export let recordings: Recording[] = [];
  export let date: string = "";

  const dispatch = createEventDispatcher<{ select: Recording }>();

  function timeToPercent(timeStr: string): number {
    const match = timeStr.match(/(\d{2}):(\d{2}):(\d{2})/);
    if (!match) return 0;
    const hours = parseInt(match[1]);
    const minutes = parseInt(match[2]);
    const seconds = parseInt(match[3]);
    return ((hours * 3600 + minutes * 60 + seconds) / 86400) * 100;
  }

  function formatTime(percent: number): string {
    const totalSeconds = Math.round((percent / 100) * 86400);
    const h = Math.floor(totalSeconds / 3600);
    const m = Math.floor((totalSeconds % 3600) / 60);
    return `${h.toString().padStart(2, "0")}:${m.toString().padStart(2, "0")}`;
  }

  const hours = Array.from({ length: 24 }, (_, i) => i);
</script>

<div class="timeline">
  <div class="hours">
    {#each hours as h}
      <span class="hour-mark">{h.toString().padStart(2, "0")}</span>
    {/each}
  </div>

  <div class="bar">
    {#each recordings as rec}
      {@const left = timeToPercent(rec.start_time)}
      {@const right = timeToPercent(rec.end_time)}
      {@const width = Math.max(right - left, 0.2)}
      <button
        class="segment"
        style="left: {left}%; width: {width}%"
        title="{rec.start_time} - {rec.end_time}"
        on:click={() => dispatch("select", rec)}
      ></button>
    {/each}
  </div>
</div>

<style>
  .timeline {
    width: 100%;
    user-select: none;
  }

  .hours {
    display: flex;
    justify-content: space-between;
    padding: 0 2px;
    margin-bottom: 4px;
  }

  .hour-mark {
    font-size: 10px;
    color: var(--text-muted);
    width: calc(100% / 24);
    text-align: center;
  }

  .bar {
    position: relative;
    height: 32px;
    background: var(--bg-secondary);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  .segment {
    position: absolute;
    top: 0;
    height: 100%;
    background: var(--accent);
    opacity: 0.6;
    border: none;
    border-radius: 0;
    padding: 0;
    cursor: pointer;
    min-width: 2px;
  }

  .segment:hover {
    opacity: 1;
  }
</style>
```

- [ ] **Step 2: Write PlaybackView.svelte**

Replace `src/lib/PlaybackView.svelte`:

```svelte
<script lang="ts">
  import { devices } from "./stores";
  import * as api from "./api";
  import type { Device, Channel, Recording } from "./types";
  import Timeline from "./Timeline.svelte";

  let selectedDevice: Device | null = null;
  let selectedChannel: Channel | null = null;
  let selectedDate = new Date().toISOString().split("T")[0];
  let recordings: Recording[] = [];
  let selectedRecording: Recording | null = null;
  let loading = false;
  let playbackUrl = "";

  async function searchRecordings() {
    if (!selectedDevice || !selectedChannel) return;
    loading = true;
    recordings = [];

    try {
      const start = `${selectedDate} 00:00:00`;
      const end = `${selectedDate} 23:59:59`;
      recordings = await api.searchRecordings(
        selectedDevice.id,
        selectedChannel.number,
        start,
        end
      );
    } catch (err) {
      console.error("Search failed:", err);
    }

    loading = false;
  }

  function handleSelectRecording(e: CustomEvent<Recording>) {
    selectedRecording = e.detail;
    if (selectedDevice) {
      const encodedPath = encodeURIComponent(e.detail.file_path);
      playbackUrl = `http://${selectedDevice.ip}/cgi-bin/RPC_Loadfile/${encodedPath}`;
    }
  }

  function selectDevice(device: Device) {
    selectedDevice = device;
    selectedChannel = device.channels[0] ?? null;
    recordings = [];
    selectedRecording = null;
  }

  function selectChannel(channel: Channel) {
    selectedChannel = channel;
    recordings = [];
    selectedRecording = null;
  }
</script>

<div class="playback">
  <div class="sidebar-panel">
    <h3>Devices</h3>
    <div class="tree">
      {#each $devices as device}
        <div class="tree-device">
          <button
            class="tree-item"
            class:active={selectedDevice?.id === device.id}
            on:click={() => selectDevice(device)}
          >
            {device.name}
          </button>
          {#if selectedDevice?.id === device.id}
            <div class="tree-channels">
              {#each device.channels as channel}
                <button
                  class="tree-item channel"
                  class:active={selectedChannel?.number === channel.number}
                  on:click={() => selectChannel(channel)}
                >
                  CH{channel.number}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>

  <div class="main-panel">
    <div class="search-bar">
      <input type="date" bind:value={selectedDate} />
      <button class="primary" on:click={searchRecordings} disabled={!selectedDevice || !selectedChannel}>
        {loading ? "Searching..." : "Search"}
      </button>
      <span class="result-count">
        {recordings.length} recording{recordings.length !== 1 ? "s" : ""} found
      </span>
    </div>

    <div class="video-container">
      {#if selectedRecording && playbackUrl}
        <video controls autoplay src={playbackUrl}>
          <track kind="captions" />
        </video>
        <div class="recording-info">
          {selectedRecording.start_time} - {selectedRecording.end_time}
        </div>
      {:else}
        <div class="no-video">
          {#if !selectedDevice}
            Select a device and channel to search recordings
          {:else if recordings.length === 0}
            No recordings. Select a date and search.
          {:else}
            Click a recording segment on the timeline
          {/if}
        </div>
      {/if}
    </div>

    <Timeline {recordings} date={selectedDate} on:select={handleSelectRecording} />

    {#if recordings.length > 0}
      <div class="recording-list">
        <table>
          <thead>
            <tr>
              <th>Start</th>
              <th>End</th>
              <th>Size</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each recordings as rec}
              <tr
                class:selected={selectedRecording?.file_path === rec.file_path}
                on:click={() => handleSelectRecording(new CustomEvent("select", { detail: rec }))}
              >
                <td>{rec.start_time}</td>
                <td>{rec.end_time}</td>
                <td>{(rec.size / 1048576).toFixed(1)} MB</td>
                <td>
                  <a
                    href="http://{selectedDevice?.ip}/cgi-bin/RPC_Loadfile/{encodeURIComponent(rec.file_path)}"
                    download
                    on:click|stopPropagation
                  >
                    Download
                  </a>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
</div>

<style>
  .playback {
    height: 100%;
    display: flex;
    gap: 12px;
  }

  .sidebar-panel {
    width: 220px;
    flex-shrink: 0;
    background: var(--bg-secondary);
    border-radius: var(--radius);
    padding: 12px;
    overflow-y: auto;
  }

  .sidebar-panel h3 {
    font-size: 13px;
    color: var(--text-secondary);
    margin-bottom: 8px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .tree {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tree-item {
    width: 100%;
    text-align: left;
    padding: 8px 10px;
    font-size: 13px;
    border-radius: var(--radius-sm);
    background: transparent;
  }

  .tree-item:hover {
    background: var(--bg-hover);
  }

  .tree-item.active {
    background: var(--bg-surface);
    color: var(--accent);
  }

  .tree-item.channel {
    padding-left: 24px;
    font-size: 12px;
  }

  .main-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }

  .search-bar {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .result-count {
    font-size: 12px;
    color: var(--text-muted);
    margin-left: auto;
  }

  .video-container {
    flex: 1;
    background: #000;
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 300px;
    position: relative;
  }

  video {
    width: 100%;
    height: 100%;
    border-radius: var(--radius);
  }

  .recording-info {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    padding: 6px 12px;
    background: rgba(0, 0, 0, 0.7);
    font-size: 12px;
    color: var(--text-secondary);
    border-radius: 0 0 var(--radius) var(--radius);
  }

  .no-video {
    color: var(--text-muted);
    font-size: 14px;
  }

  .recording-list {
    max-height: 200px;
    overflow-y: auto;
    border-radius: var(--radius);
    background: var(--bg-secondary);
  }

  .recording-list table {
    font-size: 12px;
  }

  .recording-list tr {
    cursor: pointer;
  }

  .recording-list tr.selected {
    background: var(--bg-surface);
  }

  .recording-list a {
    color: var(--accent);
    text-decoration: none;
    font-size: 11px;
  }
</style>
```

- [ ] **Step 3: Verify the app builds**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri dev
```

Expected: Playback tab shows device tree on left, date picker + search on right, timeline bar, and recording list.

- [ ] **Step 4: Commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add src/lib/Timeline.svelte src/lib/PlaybackView.svelte
git commit -m "feat: add playback view with recording search, timeline, and video player"
```

---

## Task 14: Integration & Final Polish

**Files:**
- Modify: `src-tauri/tauri.conf.json`
- Verify: all components

- [ ] **Step 1: Add CSP to allow go2rtc connections**

In `src-tauri/tauri.conf.json`, add security config to allow connecting to go2rtc on localhost:1984:

```json
{
  "app": {
    "security": {
      "csp": "default-src 'self'; connect-src 'self' http://localhost:1984 ws://localhost:1984 http://10.10.1.* ; media-src 'self' http://10.10.1.* blob:; img-src 'self' blob: data:; script-src 'self' 'unsafe-inline'"
    }
  }
}
```

- [ ] **Step 2: Verify full build**

```bash
cd /mnt/joe-data/Coding/jocam
npm run tauri build -- --debug
```

Expected: Build completes, binary produced in `src-tauri/target/debug/jocam`.

- [ ] **Step 3: Test with real devices**

1. Add a device via the Device Manager UI (10.10.1.100, admin, Joe4Lolo@@)
2. Click "Test" — should show "OK (N ch)"
3. Click "Detect Ch" — should populate channels
4. Click "Start go2rtc" — should start the Docker container
5. Switch to Live View — camera streams should appear in the grid
6. Click a tile — fullscreen with PTZ should open
7. Switch to Playback — search for recordings on a date

- [ ] **Step 4: Final commit**

```bash
cd /mnt/joe-data/Coding/jocam
git add -A
git commit -m "feat: add CSP config and finalize JoCam v1"
```
