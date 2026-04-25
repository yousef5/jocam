# Generic RTSP Camera Support — Design Spec

## Overview

Add support for generic RTSP IP cameras alongside existing Dahua NVR/DVR devices. Users enter a name and RTSP URL. The camera appears in the device tree as a single-channel device with live streaming but no Dahua-specific features (PTZ, playback, channel detection).

## Device Model Changes

Add optional `rtsp_url` field to the Device type. When set, the device is treated as a generic RTSP camera.

### Rust (`device.rs`)
```rust
pub struct Device {
    // ... existing fields ...
    pub rtsp_url: Option<String>,  // NEW: if Some, this is a generic RTSP device
}
```

### TypeScript (`types.ts`)
```typescript
interface Device {
    // ... existing fields ...
    rtspUrl?: string;
}
```

## Add Device Form

The existing `DeviceForm.svelte` gets a mode toggle at the top:

**Direct IP** (default) — existing form unchanged: name, IP, port, username, password.

**RTSP URL** — simplified form:
- Name (required text input)
- RTSP URL (required text input, placeholder: `rtsp://user:pass@ip:554/stream`)

When saving an RTSP device:
- `ip`, `port`, `username`, `password` are set to empty/default values
- `rtsp_url` is set to the entered URL
- `channels` is set to one enabled channel: `[{ number: 1, name: "Stream", enabled: true }]`

## Live Streaming

In `stream_server.rs`, the `build_rtsp_url` function checks the device's `rtsp_url` field. If set, it returns that URL directly instead of constructing a Dahua RTSP URL.

For sub-stream requests (stream name ending in `_sub`), it returns the same RTSP URL (generic cameras typically don't have a sub-stream endpoint).

## Device Tree

RTSP cameras appear in the same device list as Dahua devices. They behave identically:
- Expand/collapse shows 1 channel
- Checkbox selects for grid view
- Thumbnail via ffmpeg snapshot from the RTSP URL
- Rename works
- Click channel label opens fullscreen

## Snapshot for RTSP Devices

The existing `cmd_snapshot` uses Dahua's HTTP snapshot API. For RTSP devices, the snapshot command grabs a single frame via ffmpeg:
```
ffmpeg -rtsp_transport tcp -i <rtsp_url> -frames:v 1 -f image2pipe -c:v mjpeg pipe:1
```

## Disabled Features

For devices where `rtsp_url` is set:
- **No PTZ** — Hide PTZ button in FullscreenView
- **No channel detection** — Hide detect button in DeviceManager
- **No recording playback** — Hide Playback toggle in FullscreenView
- **No Dahua-specific snapshot** — Use ffmpeg snapshot instead

## DeviceManager Table

The devices table shows RTSP devices with:
- Name column: device name
- IP column: shows "RTSP" badge instead of IP address
- Channels column: always "1"
- No "Detect Channels" button for RTSP devices

## FullscreenView

When opening an RTSP device in fullscreen:
- Live mode works normally (stream via same mechanism)
- PTZ button hidden
- Playback button hidden
- Snapshot button works (uses ffmpeg)
- Stream quality toggle hidden (no sub-stream)

## File Changes

| File | Action | Change |
|------|--------|--------|
| `src-tauri/src/device.rs` | Modify | Add `rtsp_url: Option<String>` to Device, NewDevice, UpdateDevice |
| `src/lib/types.ts` | Modify | Add `rtspUrl?: string` to Device, NewDevice, UpdateDevice |
| `src-tauri/src/stream_server.rs` | Modify | Check `rtsp_url` in `build_rtsp_url` |
| `src-tauri/src/commands.rs` | Modify | Handle RTSP devices in `cmd_snapshot` |
| `src/lib/DeviceForm.svelte` | Modify | Add mode toggle, RTSP URL field |
| `src/lib/DeviceManager.svelte` | Modify | Show RTSP badge, hide detect button |
| `src/lib/FullscreenView.svelte` | Modify | Hide PTZ/Playback/StreamToggle for RTSP devices |
| `src/lib/DeviceTree.svelte` | Modify | Use ffmpeg snapshot for RTSP devices |
