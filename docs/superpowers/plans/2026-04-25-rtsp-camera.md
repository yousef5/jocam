# Generic RTSP Camera Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add support for generic RTSP IP cameras that appear alongside Dahua devices in the device tree with live streaming.

**Architecture:** Add an optional `rtsp_url` field to the Device model. When set, the stream server uses it directly instead of building a Dahua RTSP URL. The DeviceForm gets a mode toggle (Direct IP / RTSP URL). RTSP devices skip Dahua-specific features (PTZ, playback, channel detection).

**Tech Stack:** Svelte 4, TypeScript, Rust, Tauri IPC, ffmpeg

---

## File Structure

| File | Action | Responsibility |
|------|--------|----------------|
| `src-tauri/src/device.rs` | Modify | Add `rtsp_url` field to Device, NewDevice, UpdateDevice |
| `src/lib/types.ts` | Modify | Add `rtspUrl?` to Device, NewDevice, UpdateDevice |
| `src-tauri/src/stream_server.rs` | Modify | Use `rtsp_url` directly in `build_rtsp_url` |
| `src-tauri/src/commands.rs` | Modify | Handle RTSP devices in `cmd_snapshot` |
| `src/lib/DeviceForm.svelte` | Modify | Add mode toggle and RTSP URL field |
| `src/lib/FullscreenView.svelte` | Modify | Hide PTZ/Playback/StreamToggle for RTSP devices |
| `src/lib/api.ts` | No change | Existing functions work (NewDevice gets rtspUrl) |

---

### Task 1: Add rtsp_url to Device model (Rust + TypeScript)

**Files:**
- Modify: `src-tauri/src/device.rs`
- Modify: `src/lib/types.ts`

- [ ] **Step 1: Add `rtsp_url` to Rust structs in `device.rs`**

Add `#[serde(default)] pub rtsp_url: Option<String>` to Device, and `pub rtsp_url: Option<String>` to NewDevice and UpdateDevice. Also handle it in `add_device` and `update_device`.

In `Device` struct (after the `channels` field):
```rust
#[serde(default)]
pub rtsp_url: Option<String>,
```

In `NewDevice` struct (after `password`):
```rust
pub rtsp_url: Option<String>,
```

In `UpdateDevice` struct (after `channels`):
```rust
pub rtsp_url: Option<String>,
```

In `add_device` function, update the Device construction:
```rust
let device = Device {
    id: Uuid::new_v4().to_string(),
    name: new.name,
    ip: new.ip,
    port: new.port,
    username: new.username,
    password: new.password,
    channels: if new.rtsp_url.is_some() {
        vec![Channel { number: 1, name: "Stream".to_string(), enabled: true }]
    } else {
        Vec::new()
    },
    rtsp_url: new.rtsp_url,
};
```

In `update_device` function, add after the channels line:
```rust
if let Some(rtsp_url) = update.rtsp_url { device.rtsp_url = Some(rtsp_url); }
```

- [ ] **Step 2: Add `rtspUrl` to TypeScript types in `types.ts`**

Add `rtspUrl?: string;` to Device (after `channels`), NewDevice (after `password`), and UpdateDevice (after `channels?`).

Device:
```typescript
export interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
  channels: Channel[];
  rtspUrl?: string;
}
```

NewDevice:
```typescript
export interface NewDevice {
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
  rtspUrl?: string;
}
```

UpdateDevice:
```typescript
export interface UpdateDevice {
  name?: string;
  ip?: string;
  port?: number;
  username?: string;
  password?: string;
  channels?: Channel[];
  rtspUrl?: string;
}
```

- [ ] **Step 3: Verify build**

Run: `npm run check && cd src-tauri && cargo check`

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/device.rs src/lib/types.ts
git commit -m "feat: add rtsp_url field to Device model for generic RTSP cameras"
```

---

### Task 2: Use rtsp_url in stream server

**Files:**
- Modify: `src-tauri/src/stream_server.rs` (the `build_rtsp_url` function, around line 280)

- [ ] **Step 1: Modify `build_rtsp_url` to check `rtsp_url`**

In the `build_rtsp_url` function, before the existing loop that builds Dahua RTSP URLs, add a check: if the device has `rtsp_url` set, return it directly for both main and sub stream names.

Replace the entire `build_rtsp_url` function with:

```rust
fn build_rtsp_url(stream_name: &str) -> Option<String> {
    let devices = device::load_devices();

    for dev in &devices {
        let base = dev
            .name
            .to_lowercase()
            .replace(' ', "_")
            .replace(['(', ')', '+'], "");

        // RTSP device: use stored URL directly
        if let Some(ref rtsp_url) = dev.rtsp_url {
            for ch in &dev.channels {
                if !ch.enabled {
                    continue;
                }
                let main_name = format!("{}_ch{}", base, ch.number);
                let sub_name = format!("{}_ch{}_sub", base, ch.number);
                if stream_name == main_name || stream_name == sub_name {
                    return Some(rtsp_url.clone());
                }
            }
            continue;
        }

        // Dahua device: build RTSP URL from IP/credentials
        for ch in &dev.channels {
            if !ch.enabled {
                continue;
            }
            let main_name = format!("{}_ch{}", base, ch.number);
            let sub_name = format!("{}_ch{}_sub", base, ch.number);
            let encoded_pass = urlencoding::encode(&dev.password);

            if stream_name == main_name {
                return Some(format!(
                    "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=0",
                    dev.username, encoded_pass, dev.ip, ch.number
                ));
            }
            if stream_name == sub_name {
                return Some(format!(
                    "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=1",
                    dev.username, encoded_pass, dev.ip, ch.number
                ));
            }
        }
    }
    None
}
```

- [ ] **Step 2: Verify Rust compiles**

Run: `cd src-tauri && cargo check`

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/stream_server.rs
git commit -m "feat: stream server uses rtsp_url directly for generic RTSP devices"
```

---

### Task 3: ffmpeg snapshot for RTSP devices

**Files:**
- Modify: `src-tauri/src/commands.rs`

- [ ] **Step 1: Update `cmd_snapshot` to handle RTSP devices**

Replace the existing `cmd_snapshot` function with one that checks for `rtsp_url`. If the device has an RTSP URL, use ffmpeg to grab a single frame. Otherwise, use the existing Dahua snapshot API.

```rust
#[tauri::command]
pub async fn cmd_snapshot(device_id: String, channel: u32) -> Result<Vec<u8>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;

    if let Some(ref rtsp_url) = device.rtsp_url {
        // RTSP device: grab one frame with ffmpeg
        let output = tokio::task::spawn_blocking({
            let url = rtsp_url.clone();
            move || {
                std::process::Command::new("ffmpeg")
                    .args([
                        "-loglevel", "error",
                        "-rtsp_transport", "tcp",
                        "-i", &url,
                        "-frames:v", "1",
                        "-f", "image2pipe",
                        "-c:v", "mjpeg",
                        "-q:v", "5",
                        "pipe:1",
                    ])
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .stdin(std::process::Stdio::null())
                    .output()
            }
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("ffmpeg error: {}", e))?;

        if output.stdout.is_empty() {
            return Err("Failed to capture snapshot from RTSP stream".to_string());
        }
        return Ok(output.stdout);
    }

    // Dahua device: use HTTP snapshot API
    let client = DahuaClient::new(&device);
    client.snapshot(channel).await
}
```

- [ ] **Step 2: Verify Rust compiles**

Run: `cd src-tauri && cargo check`

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/commands.rs
git commit -m "feat: ffmpeg-based snapshot for RTSP devices"
```

---

### Task 4: Update DeviceForm with RTSP URL mode

**Files:**
- Modify: `src/lib/DeviceForm.svelte`

- [ ] **Step 1: Rewrite DeviceForm.svelte**

Replace the full contents. The key changes:
- Add a `deviceType` toggle: `"direct"` or `"rtsp"`
- In RTSP mode: show only Name + RTSP URL fields
- In Direct IP mode: show existing fields (name, IP, port, username, password)
- Submit dispatches `NewDevice` with `rtspUrl` set for RTSP mode

```svelte
<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { NewDevice } from "./types";

  export let initial: Partial<NewDevice> = {};
  export let mode: "add" | "edit" = "add";

  const dispatch = createEventDispatcher<{ submit: NewDevice; cancel: void }>();

  // Determine initial device type from the initial data
  let deviceType: "direct" | "rtsp" = initial.rtspUrl ? "rtsp" : "direct";

  let name = initial.name ?? "";
  let ip = initial.ip ?? "";
  let port = initial.port ?? 37777;
  let username = initial.username ?? "admin";
  let password = initial.password ?? "";
  let rtspUrl = initial.rtspUrl ?? "";

  let errors: Record<string, string> = {};

  function validate(): boolean {
    errors = {};
    if (!name.trim()) errors.name = "Name is required";

    if (deviceType === "direct") {
      if (!ip.trim()) errors.ip = "IP address is required";
      if (!port || port < 1 || port > 65535) errors.port = "Port must be 1–65535";
      if (!username.trim()) errors.username = "Username is required";
    } else {
      if (!rtspUrl.trim()) errors.rtspUrl = "RTSP URL is required";
      if (rtspUrl.trim() && !rtspUrl.trim().startsWith("rtsp://")) {
        errors.rtspUrl = "URL must start with rtsp://";
      }
    }

    return Object.keys(errors).length === 0;
  }

  function handleSubmit() {
    if (!validate()) return;
    if (deviceType === "rtsp") {
      dispatch("submit", {
        name: name.trim(),
        ip: "",
        port: 0,
        username: "",
        password: "",
        rtspUrl: rtspUrl.trim(),
      });
    } else {
      dispatch("submit", {
        name: name.trim(),
        ip: ip.trim(),
        port,
        username: username.trim(),
        password,
      });
    }
  }

  function handleCancel() {
    dispatch("cancel");
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") handleCancel();
  }
</script>

<svelte:window on:keydown={handleKeydown} />

<!-- svelte-ignore a11y-click-events-have-key-events a11y-no-static-element-interactions -->
<div class="overlay" on:click|self={handleCancel}>
  <div class="modal" role="dialog" aria-modal="true" aria-label={mode === "add" ? "Add Device" : "Edit Device"}>
    <div class="modal-header">
      <h2>{mode === "add" ? "Add Device" : "Edit Device"}</h2>
      <button class="close-btn" on:click={handleCancel} aria-label="Close">&#x2715;</button>
    </div>

    <form on:submit|preventDefault={handleSubmit} class="modal-body">
      <!-- Device type toggle -->
      {#if mode === "add"}
        <div class="type-toggle">
          <button
            type="button"
            class:active={deviceType === "direct"}
            on:click={() => { deviceType = "direct"; }}
          >Direct IP</button>
          <button
            type="button"
            class:active={deviceType === "rtsp"}
            on:click={() => { deviceType = "rtsp"; }}
          >RTSP URL</button>
        </div>
      {/if}

      <div class="field">
        <label for="dev-name">Name</label>
        <input
          id="dev-name"
          type="text"
          bind:value={name}
          placeholder={deviceType === "rtsp" ? "Front Door Camera" : "Front Door DVR"}
          class:error={!!errors.name}
          autocomplete="off"
        />
        {#if errors.name}<span class="error-msg">{errors.name}</span>{/if}
      </div>

      {#if deviceType === "direct"}
        <div class="row">
          <div class="field flex-3">
            <label for="dev-ip">IP Address</label>
            <input
              id="dev-ip"
              type="text"
              bind:value={ip}
              placeholder="192.168.1.100"
              class:error={!!errors.ip}
              autocomplete="off"
            />
            {#if errors.ip}<span class="error-msg">{errors.ip}</span>{/if}
          </div>
          <div class="field flex-1">
            <label for="dev-port">Port</label>
            <input
              id="dev-port"
              type="number"
              bind:value={port}
              min="1"
              max="65535"
              class:error={!!errors.port}
            />
            {#if errors.port}<span class="error-msg">{errors.port}</span>{/if}
          </div>
        </div>

        <div class="row">
          <div class="field flex-1">
            <label for="dev-username">Username</label>
            <input
              id="dev-username"
              type="text"
              bind:value={username}
              placeholder="admin"
              class:error={!!errors.username}
              autocomplete="off"
            />
            {#if errors.username}<span class="error-msg">{errors.username}</span>{/if}
          </div>
          <div class="field flex-1">
            <label for="dev-password">Password</label>
            <input
              id="dev-password"
              type="password"
              bind:value={password}
              placeholder="••••••••"
              autocomplete="new-password"
            />
          </div>
        </div>
      {:else}
        <div class="field">
          <label for="dev-rtsp">RTSP URL</label>
          <input
            id="dev-rtsp"
            type="text"
            bind:value={rtspUrl}
            placeholder="rtsp://user:pass@192.168.1.50:554/cam/realmonitor?channel=1&subtype=0"
            class:error={!!errors.rtspUrl}
            autocomplete="off"
          />
          {#if errors.rtspUrl}<span class="error-msg">{errors.rtspUrl}</span>{/if}
          <span class="hint">Full RTSP URL including credentials if needed</span>
        </div>
      {/if}

      <div class="modal-footer">
        <button type="button" on:click={handleCancel}>Cancel</button>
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
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    backdrop-filter: blur(2px);
  }

  .modal {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    width: 480px;
    max-width: calc(100vw - 48px);
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 18px 20px 14px;
    border-bottom: 1px solid var(--border);
  }

  .modal-header h2 {
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .close-btn {
    background: transparent;
    color: var(--text-muted);
    padding: 4px 8px;
    font-size: 16px;
    line-height: 1;
  }

  .close-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .modal-body {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  /* Type toggle */
  .type-toggle {
    display: flex;
    gap: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  .type-toggle button {
    flex: 1;
    padding: 8px 16px;
    font-size: 13px;
    font-weight: 500;
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: none;
    border-radius: 0;
  }

  .type-toggle button.active {
    background: var(--accent);
    color: #111;
    font-weight: 600;
  }

  .type-toggle button:hover:not(.active) {
    background: var(--bg-hover);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.4px;
  }

  input {
    width: 100%;
  }

  input.error {
    border-color: var(--danger);
  }

  .error-msg {
    font-size: 11px;
    color: var(--danger);
  }

  .hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  .row {
    display: flex;
    gap: 12px;
  }

  .flex-1 { flex: 1; }
  .flex-3 { flex: 3; }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    margin-top: 4px;
  }
</style>
```

- [ ] **Step 2: Verify Svelte compiles**

Run: `npm run check`

- [ ] **Step 3: Commit**

```bash
git add src/lib/DeviceForm.svelte
git commit -m "feat: add RTSP URL mode to device form"
```

---

### Task 5: Update FullscreenView for RTSP devices

**Files:**
- Modify: `src/lib/FullscreenView.svelte`

- [ ] **Step 1: Add `isRtsp` check and conditionally hide features**

Add a reactive variable:
```typescript
$: isRtsp = !!stream.device.rtspUrl;
```

Then wrap the PTZ, Playback, Stream quality, and Snapshot buttons conditionally:
- Hide `Playback` toggle button when `isRtsp`
- Hide `PTZ` button when `isRtsp`
- Hide `Sub Stream` toggle when `isRtsp`
- Keep `Snapshot` (it works via ffmpeg for RTSP)
- In the mode toggle, if `isRtsp`, only show Live (no Playback button)

In the actions section, change:
```svelte
<!-- Mode toggle -->
<div class="mode-toggle">
  <button class:active={mode === "live"} on:click={() => setMode("live")}>Live</button>
  {#if !isRtsp}
    <button class:active={mode === "playback"} on:click={() => setMode("playback")}>Playback</button>
  {/if}
</div>

{#if mode === "live"}
  {#if snapshotError}
    <span class="snap-error">{snapshotError}</span>
  {/if}
  <button on:click={handleSnapshot} title="Take Snapshot">
    &#x1F4F7; Snapshot
  </button>
  {#if !isRtsp}
    <button on:click={() => (useSubStream = !useSubStream)} title="Toggle stream quality">
      {useSubStream ? "Main Stream" : "Sub Stream"}
    </button>
    <button
      class:active={showPtz}
      on:click={() => (showPtz = !showPtz)}
      title="Toggle PTZ controls"
    >
      PTZ {showPtz ? "On" : "Off"}
    </button>
  {/if}
{/if}
```

- [ ] **Step 2: Verify Svelte compiles**

Run: `npm run check`

- [ ] **Step 3: Commit**

```bash
git add src/lib/FullscreenView.svelte
git commit -m "feat: hide PTZ/Playback/StreamToggle for RTSP devices in fullscreen"
```

---

### Task 6: Build and verify

- [ ] **Step 1: Run Svelte type check**

Run: `npm run check`
Expected: `0 ERRORS`

- [ ] **Step 2: Run Rust check**

Run: `cd src-tauri && cargo check`
Expected: `Finished` with no errors.

- [ ] **Step 3: Commit any fixes**

```bash
git add -A
git commit -m "fix: resolve build errors from RTSP camera feature"
```
