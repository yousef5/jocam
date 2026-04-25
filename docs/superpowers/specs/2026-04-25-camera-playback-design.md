# Camera Playback — Design Spec

## Overview

Add playback mode to the camera fullscreen view. Users toggle between Live and Playback, search recordings by date/time, play them with full transport controls (skip, scrub, speed, prev/next), and clip+download a time range via ffmpeg.

## FullscreenView Changes

Add a **Live | Playback** toggle to the top bar, next to existing Snapshot/Stream/PTZ buttons.

- **Live mode** (default): Current behavior — WebRtcPlayer streams live video.
- **Playback mode**: Hides the live stream and PTZ controls. Shows `PlaybackPanel` in the video area.
- Switching modes stops/starts the appropriate streams.

## Playback Mode Layout

```
┌─────────────────────────────────────────────────────┐
│ ← Back   Maktab — CH1    [Live] [Playback]    [PTZ]│
├─────────────────────────────────────────────────────┤
│                                                     │
│                 <video> player                      │
│           (recording from device URL)               │
│                                                     │
├─────────────────────────────────────────────────────┤
│ Date: [2026-04-25]  [08:00] - [18:00]    [Search]  │
├─────────────────────────────────────────────────────┤
│ ◄Prev -30s -10s  ▶/❚❚  +10s +30s Next►   [1x ▾]   │
│ ├──────────●──────────────────────────────┤  05:23  │
├─────────────────────────────────────────────────────┤
│ ▓▓▓░░░▓▓▓▓▓▓░░░░░▓▓░░░░░░░░░░░░░░░░░░░░░  24h    │
│      [◄──clip──►]             [Download Clip]       │
└─────────────────────────────────────────────────────┘
```

Five vertical sections below the top bar:

1. **Video player** — HTML5 `<video>` element
2. **Search bar** — Date + time range + search button
3. **Transport controls** — Prev/Next, skip, play/pause, speed
4. **Scrub bar** — Seekable progress within current recording
5. **Timeline + clip** — 24h recording segments with draggable clip handles

## Search Bar

- **Date picker**: `<input type="date">`, defaults to today, max = today.
- **Start time**: `<input type="time">`, defaults to `00:00`.
- **End time**: `<input type="time">`, defaults to `23:59`.
- **Search button**: Calls `searchRecordings(device.id, channel.number, startDateTime, endDateTime)`. Returns `Recording[]`. Populates the timeline.

## Video Player

- Standard HTML5 `<video>` element with no native controls (custom controls below).
- Source URL: `http://{device.ip}/cgi-bin/RPC_Loadfile/{encodeURIComponent(recording.file_path)}`
- Requires digest auth — the browser should already have credentials cached from previous requests, but the URL includes no auth. The Dahua device serves video at this endpoint when accessed from the same network.
- Autoplay when a recording is selected.

## Transport Controls

### Buttons (left to right)

| Button | Action |
|--------|--------|
| ◄ Prev | Jump to previous recording in the list |
| -30s | `video.currentTime -= 30` |
| -10s | `video.currentTime -= 10` |
| ▶ / ❚❚ | Toggle play/pause |
| +10s | `video.currentTime += 10` |
| +30s | `video.currentTime += 30` |
| Next ► | Jump to next recording in the list |
| Speed ▾ | Dropdown: 0.5x, 1x, 2x, 4x — sets `video.playbackRate` |

### Scrub Bar

- `<input type="range">` bound to `video.currentTime` / `video.duration`.
- Shows elapsed time on the right: `MM:SS / MM:SS`.
- Updates in real-time via `timeupdate` event.
- Dragging seeks within the current recording.

## Timeline with Clip Handles

### 24-Hour Timeline

- Horizontal bar representing 00:00–23:59.
- Recording segments rendered as colored bars (positioned by start/end time as percentage of day).
- Click a segment to select that recording and start playback.
- Current playback position shown as a vertical marker on the timeline.
- Hour markers (0, 3, 6, 9, 12, 15, 18, 21) with tick lines.

### Clip Range Handles

- Two draggable handles overlaid on the timeline.
- Left handle = clip start, right handle = clip end.
- Handles snap to recording boundaries (can't select empty gaps).
- Selected range shown as a highlighted overlay between the handles.
- Range time displayed as text: `08:15:00 — 08:45:00`.
- Hidden by default, shown when user starts dragging on the timeline.

### Download Clip Button

- Shown when a clip range is selected.
- Click triggers `cmd_download_clip` backend command.
- Shows progress state: "Downloading..." with a spinner while the backend processes.
- On success: triggers browser file save dialog with the MP4 file.
- On error: shows error message inline.

## Backend: cmd_download_clip

### Rust Command

```
cmd_download_clip(device_id, channel, file_path, start_offset, duration) -> Vec<u8>
```

Parameters:
- `device_id`: String — device UUID to look up IP/credentials
- `channel`: u32 — channel number
- `file_path`: String — recording file path on device
- `start_offset`: f64 — seconds from start of recording to begin clip
- `duration`: f64 — clip duration in seconds

### Implementation

1. Look up device by ID to get IP, username, password.
2. Build source URL: `http://{ip}/cgi-bin/RPC_Loadfile/{encoded_file_path}`
3. Spawn ffmpeg:
   ```
   ffmpeg -ss {start_offset} -i {source_url} -t {duration} -c:v copy -c:a copy -f mp4 -movflags +faststart pipe:1
   ```
   - Uses `-c:v copy -c:a copy` for fast passthrough (no re-encoding).
   - `-movflags +faststart` puts moov atom at the front for immediate playback.
   - Falls back to re-encode if copy fails (some `.dav` files need transcoding).
4. Read ffmpeg stdout into `Vec<u8>`.
5. Return MP4 bytes to frontend.

### Auth for ffmpeg

The Dahua `RPC_Loadfile` endpoint requires digest auth. ffmpeg supports HTTP digest auth via the URL:
```
http://{username}:{password}@{ip}/cgi-bin/RPC_Loadfile/{path}
```

## Component Structure

### Modified Files

| File | Changes |
|------|---------|
| `src/lib/FullscreenView.svelte` | Add Live/Playback toggle, conditionally render PlaybackPanel or WebRtcPlayer |
| `src-tauri/src/commands.rs` | Add `cmd_download_clip` command |
| `src-tauri/src/dahua.rs` | Add `download_clip` function |
| `src/lib/api.ts` | Add `downloadClip` function |

### New Files

| File | Responsibility |
|------|---------------|
| `src/lib/PlaybackPanel.svelte` | Search bar, video player, transport controls, scrub bar. Manages recording list and current recording state. |
| `src/lib/PlaybackTimeline.svelte` | 24h timeline with recording segments, clip range handles, download button. Dispatches events for recording selection and clip range changes. |

### Unchanged Files

`CameraTile.svelte`, `WebRtcPlayer.svelte`, `DeviceTree.svelte`, `LiveView.svelte`, `PtzControls.svelte` — no changes.

## State Flow

```
FullscreenView
  └─ mode: "live" | "playback"
  └─ PlaybackPanel (when mode === "playback")
       ├─ device, channel (from stream prop)
       ├─ recordings: Recording[] (from search)
       ├─ currentIndex: number (selected recording)
       ├─ videoEl: HTMLVideoElement (bound)
       ├─ playbackRate: number (0.5 | 1 | 2 | 4)
       └─ PlaybackTimeline
            ├─ recordings (passed as prop)
            ├─ currentRecording (highlighted)
            ├─ clipStart, clipEnd (drag handles)
            └─ dispatches: select(recording), clip(start, end)
```

All state is local to PlaybackPanel — no global stores needed. The panel receives `device` and `channel` from FullscreenView's stream prop.
