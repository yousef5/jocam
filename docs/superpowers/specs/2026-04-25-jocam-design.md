# JoCam — Dahua DVR/NVR Desktop Viewer

## Overview

JoCam is a Tauri desktop app for managing and viewing Dahua DVR/NVR devices. It provides live camera grid viewing, full-screen view with PTZ control, recorded footage playback, and device management. Built with Tauri (Rust backend) + Svelte 5 (TypeScript frontend), using go2rtc in Docker for RTSP-to-WebRTC stream conversion.

## Target Environment

- **OS**: Linux (CachyOS, Hyprland)
- **Project path**: `/mnt/joe-data/Coding/jocam`
- **Devices**: 9 Dahua DVR/NVRs on `10.10.1.x` network, port 37777, up to 32 channels each
- **Dependencies**: Docker (installed), Node.js 25, Rust, ffmpeg

## Architecture

```
┌─────────────────────────────────────┐
│           JoCam (Tauri App)         │
│  ┌───────────────────────────────┐  │
│  │     Svelte Frontend (UI)      │  │
│  │  - Grid View (WebRTC players) │  │
│  │  - Full-screen + PTZ controls │  │
│  │  - Playback browser           │  │
│  │  - Device manager             │  │
│  └──────────┬────────────────────┘  │
│             │ Tauri IPC              │
│  ┌──────────▼────────────────────┐  │
│  │     Rust Backend              │  │
│  │  - Device config read/write   │  │
│  │  - go2rtc API client          │  │
│  │  - Dahua HTTP API client      │  │
│  │  - Docker management          │  │
│  └──────────┬────────────────────┘  │
└─────────────┼───────────────────────┘
              │
    ┌─────────▼─────────┐     ┌──────────────────┐
    │  go2rtc (Docker)   │────▶│  Dahua Devices    │
    │  - RTSP → WebRTC   │     │  10.10.1.x:37777  │
    │  - API :1984       │     │  (9 DVR/NVRs)     │
    │  - WebRTC :8555    │     └──────────────────┘
    └────────────────────┘
```

### Data Flow

1. Rust backend reads device config, generates go2rtc YAML with all RTSP streams
2. go2rtc connects to each device's channels via RTSP
3. Svelte frontend displays WebRTC streams from go2rtc API (port 1984)
4. PTZ commands: Svelte → Tauri IPC → Rust → Dahua HTTP API directly
5. Playback: Rust queries Dahua file search API, streams recorded files via HTTP

## Features

### F1: Live Camera Grid View

- Configurable grid layouts: 2x2, 3x3, 4x4, custom
- Device/group filter to show subset of cameras
- Each tile displays: WebRTC stream + device name + channel name overlay
- Right-click context menu: snapshot, toggle main/sub stream quality
- Page navigation when cameras exceed grid size
- Fullscreen toggle for entire grid

### F2: Full-Screen Camera View with PTZ

- Single camera fills the app window
- PTZ overlay panel (bottom-right): 8-directional pad, zoom +/-, focus +/-, iris +/-
- Top overlay: camera name, back button, snapshot button, stream quality toggle (main/sub)
- ESC or back button returns to grid view

### F3: Recorded Footage Playback

- Left panel: device/channel tree selector
- Top: date picker + time range selector
- Center: video player with play, pause, seek, playback speed controls
- Bottom: timeline bar with colored blocks showing available recording segments
- Download button for exporting clips

### F4: Device Management

- Table view: device name, IP, port, username, status (online/offline), detected channel count
- Add device: manual form (name, IP, port, username, password)
- Edit device: inline or modal form
- Delete device: with confirmation
- Import from XML: file picker, parses Dahua SmartPSS XML format (note: encrypted passwords are ignored, user enters actual password)
- Test connection: validates connectivity and credentials
- Auto-detect channels: queries device for `MaxVideoInputNum`

## UI Layout

### App Shell

- **Sidebar** (left, collapsible): navigation icons for Live View, Playback, Devices
- **Main content area**: active screen
- **Theme**: clean modern dark theme

### Screens

1. **Live View** — default screen, camera grid
2. **Playback** — recording search and playback
3. **Devices** — device CRUD and management

## Technical Details

### go2rtc Configuration

Auto-generated `~/.config/jocam/go2rtc.yaml`:

```yaml
streams:
  maktab_ch1: rtsp://{user}:{pass}@10.10.1.100:554/cam/realmonitor?channel=1&subtype=0
  maktab_ch1_sub: rtsp://{user}:{pass}@10.10.1.100:554/cam/realmonitor?channel=1&subtype=1
  # ... auto-generated for all detected channels
```

- Container: `alexxit/go2rtc:latest` with `network_mode: host`
- Ports: 1984 (HTTP API), 8555 (WebRTC)
- Config volume: `~/.config/jocam/go2rtc.yaml:/config/go2rtc.yaml`
- Restart policy: `unless-stopped`

### Device Storage

File: `~/.config/jocam/devices.json`

```json
[
  {
    "id": "uuid",
    "name": "maktab",
    "ip": "10.10.1.100",
    "port": 37777,
    "username": "admin",
    "password": "********",
    "channels": [
      { "number": 1, "name": "Channel 1", "enabled": true }
    ]
  }
]
```

- On first run: import from `device.xml` if provided (user must enter actual password since XML passwords are encrypted)
- Passwords stored in plaintext (local-only app, same approach as SmartPSS)

### Dahua HTTP API

All requests use Dahua Digest authentication.

| Operation | Endpoint |
|-----------|----------|
| Channel count | `GET /cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum` |
| PTZ control | `GET /cgi-bin/ptz.cgi?action=start&channel={n}&code={Dir}&arg1=0&arg2={speed}&arg3=0` |
| PTZ stop | `GET /cgi-bin/ptz.cgi?action=stop&channel={n}&code={Dir}&arg1=0&arg2=0&arg3=0` |
| File search create | `GET /cgi-bin/mediaFileFind.cgi?action=factory.create` |
| File search query | `GET /cgi-bin/mediaFileFind.cgi?action=findFile&object={id}&condition.Channel={ch}&condition.StartTime=...&condition.EndTime=...` |
| File search next | `GET /cgi-bin/mediaFileFind.cgi?action=findNextFile&object={id}&count=100` |
| File search close | `GET /cgi-bin/mediaFileFind.cgi?action=close&object={id}` |
| Playback stream | `GET /cgi-bin/RPC_Loadfile/{filepath}` |
| Snapshot | `GET /cgi-bin/snapshot.cgi?channel={n}` |

### Tauri IPC Commands

```rust
// Device management
get_devices() -> Vec<Device>
add_device(device: NewDevice) -> Device
update_device(id: String, device: UpdateDevice) -> Device
delete_device(id: String) -> bool
test_connection(ip: String, port: u16, username: String, password: String) -> ConnectionResult
detect_channels(device_id: String) -> Vec<Channel>
import_xml(path: String) -> Vec<Device>

// go2rtc management
get_go2rtc_status() -> GoStatus
restart_go2rtc() -> bool

// Camera control
ptz_control(device_id: String, channel: u32, action: PtzAction, speed: u8) -> bool
ptz_stop(device_id: String, channel: u32) -> bool
get_snapshot(device_id: String, channel: u32) -> Vec<u8>

// Playback
search_recordings(device_id: String, channel: u32, start: DateTime, end: DateTime) -> Vec<Recording>
```

### Frontend Stack

- **Framework**: Svelte 5 + TypeScript
- **WebRTC player**: go2rtc JS API (`go2rtc.min.js`)
- **Layout**: CSS Grid for camera tiles
- **Components**: custom (no component library)
- **Theme**: clean modern dark, custom CSS variables

### Docker Compose

File: `~/.config/jocam/docker-compose.yml`

```yaml
version: "3"
services:
  go2rtc:
    image: alexxit/go2rtc:latest
    container_name: jocam-go2rtc
    network_mode: host
    volumes:
      - ./go2rtc.yaml:/config/go2rtc.yaml
    restart: unless-stopped
```

### Rust Crates (key dependencies)

- `tauri` — app framework
- `serde` / `serde_json` — serialization
- `reqwest` — HTTP client for Dahua API
- `digest-auth` — Dahua digest authentication
- `uuid` — device IDs
- `quick-xml` — XML import parsing
- `tokio` — async runtime
- `bollard` — Docker API client (manage go2rtc container)

## Out of Scope

- Motion detection / alerts
- Multi-user / authentication
- Cloud storage / remote access
- Audio streaming
- Mobile app
