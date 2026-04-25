# Camera Playback Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add playback mode to the camera fullscreen view with recording search, transport controls, scrub bar, and clip download via ffmpeg.

**Architecture:** FullscreenView gets a Live/Playback toggle. Playback mode renders a new PlaybackPanel component containing search, video player, custom transport controls (skip, speed, prev/next), and a PlaybackTimeline with draggable clip handles. Clip download goes through a new Rust backend command that fetches the recording from the device and trims it with ffmpeg.

**Tech Stack:** Svelte 4, TypeScript, Tauri IPC, Rust, ffmpeg (CLI), Dahua HTTP API (RPC_Loadfile with digest auth)

---

## File Structure

| File | Action | Responsibility |
|------|--------|----------------|
| `src-tauri/src/dahua.rs` | Modify | Add `download_clip` method to `DahuaClient` |
| `src-tauri/src/commands.rs` | Modify | Add `cmd_download_clip` Tauri command |
| `src-tauri/src/lib.rs` | Modify | Register `cmd_download_clip` in invoke handler |
| `src/lib/api.ts` | Modify | Add `downloadClip` function |
| `src/lib/PlaybackTimeline.svelte` | Create | 24h timeline with recording segments + draggable clip range handles + download button |
| `src/lib/PlaybackPanel.svelte` | Create | Search bar, video player, custom transport controls, scrub bar, integrates PlaybackTimeline |
| `src/lib/FullscreenView.svelte` | Modify | Add Live/Playback toggle, conditionally render PlaybackPanel or WebRtcPlayer |

---

### Task 1: Backend clip download command

**Files:**
- Modify: `src-tauri/src/dahua.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Add `download_clip` to `DahuaClient` in `dahua.rs`**

Add this method to the `impl DahuaClient` block, after the `search_recordings` method (after line 236):

```rust
pub fn download_clip(
    &self,
    file_path: &str,
    start_offset: f64,
    duration: f64,
) -> Result<Vec<u8>, String> {
    let encoded_path = urlencoding::encode(file_path);
    let source_url = format!(
        "http://{}:{}@{}/cgi-bin/RPC_Loadfile/{}",
        self.username,
        urlencoding::encode(&self.password),
        self.ip,
        encoded_path
    );

    let mut child = std::process::Command::new("ffmpeg")
        .args([
            "-ss", &format!("{:.2}", start_offset),
            "-i", &source_url,
            "-t", &format!("{:.2}", duration),
            "-c", "copy",
            "-f", "mp4",
            "-movflags", "+faststart",
            "pipe:1",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start ffmpeg: {}", e))?;

    let output = child.wait_with_output().map_err(|e| format!("ffmpeg error: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Retry with re-encoding if copy mode failed
        let mut child = std::process::Command::new("ffmpeg")
            .args([
                "-ss", &format!("{:.2}", start_offset),
                "-i", &source_url,
                "-t", &format!("{:.2}", duration),
                "-c:v", "libx264",
                "-preset", "fast",
                "-c:a", "aac",
                "-f", "mp4",
                "-movflags", "+frag_keyframe+empty_moov",
                "pipe:1",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start ffmpeg (transcode): {}", e))?;

        let output = child.wait_with_output().map_err(|e| format!("ffmpeg transcode error: {}", e))?;
        if !output.status.success() {
            let stderr2 = String::from_utf8_lossy(&output.stderr);
            return Err(format!("ffmpeg failed: {}", stderr2.chars().take(500).collect::<String>()));
        }
        return Ok(output.stdout);
    }

    Ok(output.stdout)
}
```

- [ ] **Step 2: Add `cmd_download_clip` to `commands.rs`**

Add before the `fn regenerate_go2rtc_config()` function:

```rust
#[tauri::command]
pub async fn cmd_download_clip(
    device_id: String,
    file_path: String,
    start_offset: f64,
    duration: f64,
) -> Result<Vec<u8>, String> {
    let device = device::get_device(&device_id).ok_or("Device not found")?;
    let client = DahuaClient::new(&device);
    // Run blocking ffmpeg on a thread pool to avoid blocking the async runtime
    tokio::task::spawn_blocking(move || {
        client.download_clip(&file_path, start_offset, duration)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}
```

- [ ] **Step 3: Register command in `lib.rs`**

Add `cmd_download_clip` to the `generate_handler!` macro in `src-tauri/src/lib.rs`:

```rust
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
    cmd_start_stream,
    cmd_stop_stream,
    cmd_download_clip,
])
```

- [ ] **Step 4: Verify Rust compiles**

Run: `cd src-tauri && cargo check`
Expected: `Finished` with no errors.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/dahua.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: add clip download backend command with ffmpeg"
```

---

### Task 2: Frontend API and PlaybackTimeline component

**Files:**
- Modify: `src/lib/api.ts`
- Create: `src/lib/PlaybackTimeline.svelte`

- [ ] **Step 1: Add `downloadClip` to `api.ts`**

Append to `src/lib/api.ts`:

```typescript
export async function downloadClip(deviceId: string, filePath: string, startOffset: number, duration: number): Promise<number[]> { return invoke("cmd_download_clip", { deviceId, filePath, startOffset, duration }); }
```

- [ ] **Step 2: Create `src/lib/PlaybackTimeline.svelte`**

This component renders a 24-hour timeline with recording segments and draggable clip range handles.

Props:
- `recordings: Recording[]` — list of recordings for the day
- `currentRecording: Recording | null` — currently playing recording (highlighted)

Events dispatched:
- `select` — `Recording` — when user clicks a segment
- `clip` — `{ startSeconds: number, endSeconds: number }` — when clip range changes

```svelte
<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { Recording } from "./types";

  export let recordings: Recording[] = [];
  export let currentRecording: Recording | null = null;

  const dispatch = createEventDispatcher<{
    select: Recording;
    clip: { startSeconds: number; endSeconds: number };
  }>();

  const hours = Array.from({ length: 24 }, (_, i) => i);

  function toSecondsOfDay(dt: string): number {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  function toPct(seconds: number): number {
    return Math.min(100, Math.max(0, (seconds / 86400) * 100));
  }

  function formatTime(seconds: number): string {
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = Math.floor(seconds % 60);
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }

  function formatRecTime(dt: string): string {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return dt;
    return d.toLocaleTimeString("en-US", { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  // --- Clip range state ---
  let clipStartPct = -1;
  let clipEndPct = -1;
  let dragging: "start" | "end" | "new" | null = null;
  let trackEl: HTMLDivElement;

  $: hasClip = clipStartPct >= 0 && clipEndPct >= 0 && clipEndPct > clipStartPct;
  $: clipStartSeconds = (clipStartPct / 100) * 86400;
  $: clipEndSeconds = (clipEndPct / 100) * 86400;

  function pctFromEvent(e: MouseEvent): number {
    if (!trackEl) return 0;
    const rect = trackEl.getBoundingClientRect();
    return Math.min(100, Math.max(0, ((e.clientX - rect.left) / rect.width) * 100));
  }

  function handleTrackMouseDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const pct = pctFromEvent(e);
    // Start a new clip selection
    clipStartPct = pct;
    clipEndPct = pct;
    dragging = "new";
    e.preventDefault();
  }

  function handleMouseMove(e: MouseEvent) {
    if (!dragging) return;
    const pct = pctFromEvent(e);
    if (dragging === "new" || dragging === "end") {
      clipEndPct = Math.max(clipStartPct + 0.1, pct);
    } else if (dragging === "start") {
      clipStartPct = Math.min(clipEndPct - 0.1, pct);
    }
  }

  function handleMouseUp() {
    if (dragging) {
      dragging = null;
      if (hasClip) {
        dispatch("clip", { startSeconds: clipStartSeconds, endSeconds: clipEndSeconds });
      }
    }
  }

  function handleHandleMouseDown(e: MouseEvent, which: "start" | "end") {
    e.stopPropagation();
    e.preventDefault();
    dragging = which;
  }

  function clearClip() {
    clipStartPct = -1;
    clipEndPct = -1;
  }

  // Tooltip
  let hoveredRec: Recording | null = null;
  let tooltipX = 0;
  let tooltipY = 0;
</script>

<svelte:window on:mousemove={handleMouseMove} on:mouseup={handleMouseUp} />

<div class="timeline">
  <!-- Hour markers -->
  <div class="hour-markers">
    {#each hours as h}
      {#if h % 3 === 0}
        <div class="hour-label" style="left: {toPct(h * 3600)}%">
          {String(h).padStart(2, "0")}
        </div>
      {/if}
    {/each}
  </div>

  <!-- Bar track -->
  <!-- svelte-ignore a11y-no-static-element-interactions -->
  <div
    class="bar-track"
    bind:this={trackEl}
    on:mousedown={handleTrackMouseDown}
  >
    <!-- Tick lines -->
    {#each hours as h}
      <div class="tick" style="left: {toPct(h * 3600)}%"></div>
    {/each}

    <!-- Recording segments -->
    {#each recordings as rec (rec.file_path)}
      {@const startPct = toPct(toSecondsOfDay(rec.start_time))}
      {@const endPct = toPct(toSecondsOfDay(rec.end_time))}
      {@const widthPct = Math.max(0.3, endPct - startPct)}
      <button
        class="segment"
        class:active={currentRecording === rec}
        style="left: {startPct}%; width: {widthPct}%;"
        on:click|stopPropagation={() => dispatch("select", rec)}
        on:mouseenter={() => { hoveredRec = rec; }}
        on:mouseleave={() => { hoveredRec = null; }}
        on:mousemove={(e) => { tooltipX = e.clientX; tooltipY = e.clientY; }}
        aria-label="Recording {formatRecTime(rec.start_time)} to {formatRecTime(rec.end_time)}"
      ></button>
    {/each}

    <!-- Clip range overlay -->
    {#if hasClip}
      <div
        class="clip-overlay"
        style="left: {clipStartPct}%; width: {clipEndPct - clipStartPct}%;"
      ></div>
      <!-- svelte-ignore a11y-no-static-element-interactions -->
      <div
        class="clip-handle clip-handle-start"
        style="left: {clipStartPct}%;"
        on:mousedown={(e) => handleHandleMouseDown(e, "start")}
      ></div>
      <!-- svelte-ignore a11y-no-static-element-interactions -->
      <div
        class="clip-handle clip-handle-end"
        style="left: {clipEndPct}%;"
        on:mousedown={(e) => handleHandleMouseDown(e, "end")}
      ></div>
    {/if}
  </div>

  <!-- Clip info row -->
  <div class="clip-info">
    {#if hasClip}
      <span class="clip-range">{formatTime(clipStartSeconds)} — {formatTime(clipEndSeconds)}</span>
      <button class="clip-clear" on:click={clearClip}>Clear</button>
    {:else}
      <span class="clip-hint">Drag on timeline to select clip range</span>
    {/if}
  </div>

  <!-- Tooltip -->
  {#if hoveredRec}
    <div class="tooltip" style="left: {tooltipX}px; top: {tooltipY - 52}px;">
      <span class="tip-time">{formatRecTime(hoveredRec.start_time)}</span>
      <span class="tip-sep">–</span>
      <span class="tip-time">{formatRecTime(hoveredRec.end_time)}</span>
    </div>
  {/if}

  {#if recordings.length === 0}
    <div class="no-recs">No recordings found</div>
  {/if}
</div>

<style>
  .timeline {
    position: relative;
    width: 100%;
    user-select: none;
    padding: 4px 0 0;
  }

  .hour-markers {
    position: relative;
    height: 16px;
    margin-bottom: 2px;
  }

  .hour-label {
    position: absolute;
    transform: translateX(-50%);
    font-size: 9px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .hour-label:first-child { transform: translateX(0); }

  .bar-track {
    position: relative;
    height: 32px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow: visible;
    cursor: crosshair;
  }

  .tick {
    position: absolute;
    top: 0;
    width: 1px;
    height: 100%;
    background: rgba(255, 255, 255, 0.04);
    pointer-events: none;
  }

  .segment {
    position: absolute;
    top: 3px;
    height: calc(100% - 6px);
    background: var(--accent);
    opacity: 0.65;
    border-radius: 2px;
    border: none;
    padding: 0;
    cursor: pointer;
    transition: opacity 0.1s;
    min-width: 3px;
    z-index: 1;
  }

  .segment:hover, .segment.active {
    opacity: 1;
  }

  /* Clip overlay */
  .clip-overlay {
    position: absolute;
    top: 0;
    height: 100%;
    background: rgba(255, 167, 38, 0.25);
    border-top: 2px solid var(--warning);
    border-bottom: 2px solid var(--warning);
    pointer-events: none;
    z-index: 2;
  }

  .clip-handle {
    position: absolute;
    top: -2px;
    width: 8px;
    height: calc(100% + 4px);
    background: var(--warning);
    border-radius: 2px;
    cursor: ew-resize;
    z-index: 3;
    transform: translateX(-50%);
  }

  .clip-handle:hover {
    background: #ffb74d;
  }

  /* Clip info */
  .clip-info {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0 2px;
    min-height: 22px;
  }

  .clip-range {
    font-size: 11px;
    color: var(--warning);
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
  }

  .clip-hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  .clip-clear {
    padding: 2px 8px;
    font-size: 10px;
    background: transparent;
    color: var(--text-muted);
    border: 1px solid var(--border);
  }

  .clip-clear:hover {
    color: var(--text-primary);
    border-color: var(--text-muted);
  }

  /* Tooltip */
  .tooltip {
    position: fixed;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-size: 11px;
    color: var(--text-primary);
    white-space: nowrap;
    pointer-events: none;
    z-index: 9999;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
    display: flex;
    gap: 4px;
  }

  .tip-time {
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
  }

  .tip-sep { color: var(--text-muted); }

  .no-recs {
    text-align: center;
    font-size: 11px;
    color: var(--text-muted);
    padding: 4px 0;
  }
</style>
```

- [ ] **Step 3: Commit**

```bash
git add src/lib/api.ts src/lib/PlaybackTimeline.svelte
git commit -m "feat: add PlaybackTimeline component with clip range handles and downloadClip API"
```

---

### Task 3: PlaybackPanel component

**Files:**
- Create: `src/lib/PlaybackPanel.svelte`

- [ ] **Step 1: Create `src/lib/PlaybackPanel.svelte`**

This is the main playback UI: search bar, video player with custom controls, scrub bar, and timeline.

```svelte
<script lang="ts">
  import { onDestroy } from "svelte";
  import { searchRecordings, downloadClip } from "./api";
  import type { Device, Channel, Recording } from "./types";
  import PlaybackTimeline from "./PlaybackTimeline.svelte";

  export let device: Device;
  export let channel: Channel;

  // --- Search state ---
  function todayStr(): string {
    return new Date().toISOString().slice(0, 10);
  }

  let searchDate = todayStr();
  let startTime = "00:00";
  let endTime = "23:59";
  let searching = false;
  let searchError = "";
  let recordings: Recording[] = [];

  async function handleSearch() {
    searching = true;
    searchError = "";
    recordings = [];
    currentIndex = -1;
    try {
      const start = `${searchDate} ${startTime}:00`;
      const end = `${searchDate} ${endTime}:59`;
      recordings = await searchRecordings(device.id, channel.number, start, end);
    } catch (e: any) {
      searchError = String(e);
    } finally {
      searching = false;
    }
  }

  // --- Player state ---
  let videoEl: HTMLVideoElement;
  let currentIndex = -1;
  let isPlaying = false;
  let currentTime = 0;
  let duration = 0;
  let playbackRate = 1;

  $: currentRecording = currentIndex >= 0 && currentIndex < recordings.length
    ? recordings[currentIndex] : null;

  $: videoSrc = (() => {
    if (!currentRecording) return "";
    const encoded = encodeURIComponent(currentRecording.file_path);
    return `http://${device.ip}/cgi-bin/RPC_Loadfile/${encoded}`;
  })();

  function playRecording(rec: Recording) {
    const idx = recordings.indexOf(rec);
    if (idx >= 0) currentIndex = idx;
  }

  function prevRecording() {
    if (currentIndex > 0) currentIndex--;
  }

  function nextRecording() {
    if (currentIndex < recordings.length - 1) currentIndex++;
  }

  function togglePlay() {
    if (!videoEl) return;
    if (videoEl.paused) videoEl.play();
    else videoEl.pause();
  }

  function skip(seconds: number) {
    if (!videoEl) return;
    videoEl.currentTime = Math.max(0, Math.min(videoEl.duration || 0, videoEl.currentTime + seconds));
  }

  function setSpeed(rate: number) {
    playbackRate = rate;
    if (videoEl) videoEl.playbackRate = rate;
  }

  function handleTimeUpdate() {
    if (videoEl) {
      currentTime = videoEl.currentTime;
      duration = videoEl.duration || 0;
      isPlaying = !videoEl.paused;
    }
  }

  function handleScrub(e: Event) {
    const target = e.target as HTMLInputElement;
    if (videoEl) videoEl.currentTime = parseFloat(target.value);
  }

  function handlePlay() { isPlaying = true; }
  function handlePause() { isPlaying = false; }

  function formatDuration(secs: number): string {
    if (!isFinite(secs) || isNaN(secs)) return "00:00";
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }

  // --- Clip download ---
  let clipRange: { startSeconds: number; endSeconds: number } | null = null;
  let downloading = false;
  let downloadError = "";

  function handleClipChange(e: CustomEvent<{ startSeconds: number; endSeconds: number }>) {
    clipRange = e.detail;
  }

  async function handleDownloadClip() {
    if (!clipRange || !currentRecording) return;
    downloading = true;
    downloadError = "";

    // Find all recordings that overlap the clip range
    // For simplicity, download from the current recording with offset
    try {
      const recStartSeconds = toSecondsOfDay(currentRecording.start_time);
      const startOffset = Math.max(0, clipRange.startSeconds - recStartSeconds);
      const clipDuration = clipRange.endSeconds - clipRange.startSeconds;

      const bytes: number[] = await downloadClip(
        device.id,
        currentRecording.file_path,
        startOffset,
        clipDuration
      );

      const blob = new Blob([new Uint8Array(bytes)], { type: "video/mp4" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `clip_${device.name}_CH${channel.number}_${Date.now()}.mp4`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e: any) {
      downloadError = String(e);
      setTimeout(() => { downloadError = ""; }, 5000);
    } finally {
      downloading = false;
    }
  }

  function toSecondsOfDay(dt: string): number {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  // --- Keyboard shortcuts ---
  function handleKeydown(e: KeyboardEvent) {
    if (e.target instanceof HTMLInputElement) return;
    switch (e.key) {
      case " ": e.preventDefault(); togglePlay(); break;
      case "ArrowLeft": skip(-10); break;
      case "ArrowRight": skip(10); break;
    }
  }

  // --- Cleanup ---
  let speedMenuOpen = false;
  const speeds = [0.5, 1, 2, 4];
</script>

<svelte:window on:keydown={handleKeydown} />

<div class="playback-panel">
  <!-- Search bar -->
  <div class="search-bar">
    <input type="date" bind:value={searchDate} max={todayStr()} />
    <input type="time" bind:value={startTime} />
    <span class="time-sep">—</span>
    <input type="time" bind:value={endTime} />
    <button class="primary" on:click={handleSearch} disabled={searching}>
      {searching ? "Searching..." : "Search"}
    </button>
    {#if recordings.length > 0}
      <span class="result-count">{recordings.length} recording{recordings.length !== 1 ? "s" : ""}</span>
    {/if}
    {#if searchError}
      <span class="search-error">{searchError}</span>
    {/if}
  </div>

  <!-- Video player -->
  <div class="player-area">
    {#if currentRecording}
      <!-- svelte-ignore a11y-media-has-caption -->
      <video
        bind:this={videoEl}
        src={videoSrc}
        autoplay
        on:timeupdate={handleTimeUpdate}
        on:play={handlePlay}
        on:pause={handlePause}
        on:loadedmetadata={handleTimeUpdate}
        class="video-player"
      ></video>
    {:else}
      <div class="player-empty">
        <div class="player-empty-icon">&#x25B6;</div>
        <p>{recordings.length > 0 ? "Click a recording to play" : "Search for recordings to start"}</p>
      </div>
    {/if}
  </div>

  <!-- Transport controls -->
  <div class="transport">
    <div class="transport-buttons">
      <button on:click={prevRecording} disabled={currentIndex <= 0} title="Previous recording">&#x23EE;</button>
      <button on:click={() => skip(-30)} title="-30s">-30</button>
      <button on:click={() => skip(-10)} title="-10s">-10</button>
      <button class="play-btn" on:click={togglePlay} title={isPlaying ? "Pause" : "Play"}>
        {#if isPlaying}&#x23F8;{:else}&#x25B6;{/if}
      </button>
      <button on:click={() => skip(10)} title="+10s">+10</button>
      <button on:click={() => skip(30)} title="+30s">+30</button>
      <button on:click={nextRecording} disabled={currentIndex >= recordings.length - 1} title="Next recording">&#x23ED;</button>

      <!-- Speed selector -->
      <div class="speed-wrapper">
        <button class="speed-btn" on:click={() => { speedMenuOpen = !speedMenuOpen; }}>
          {playbackRate}x
        </button>
        {#if speedMenuOpen}
          <div class="speed-menu">
            {#each speeds as s}
              <button
                class:active={playbackRate === s}
                on:click={() => { setSpeed(s); speedMenuOpen = false; }}
              >{s}x</button>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    <!-- Scrub bar -->
    <div class="scrub-row">
      <input
        type="range"
        class="scrub-bar"
        min="0"
        max={duration || 1}
        step="0.1"
        value={currentTime}
        on:input={handleScrub}
      />
      <span class="time-display">
        {formatDuration(currentTime)} / {formatDuration(duration)}
      </span>
    </div>
  </div>

  <!-- Timeline with clip -->
  <div class="timeline-section">
    <PlaybackTimeline
      {recordings}
      {currentRecording}
      on:select={(e) => playRecording(e.detail)}
      on:clip={handleClipChange}
    />
    {#if clipRange}
      <div class="clip-download-row">
        {#if downloadError}
          <span class="download-error">{downloadError}</span>
        {/if}
        <button
          class="download-btn"
          on:click={handleDownloadClip}
          disabled={downloading || !currentRecording}
        >
          {#if downloading}Downloading...{:else}&#x2913; Download Clip{/if}
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .playback-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: #000;
  }

  /* Search bar */
  .search-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .search-bar input[type="date"],
  .search-bar input[type="time"] {
    padding: 5px 8px;
    font-size: 12px;
    width: auto;
  }

  .time-sep {
    color: var(--text-muted);
    font-size: 12px;
  }

  .result-count {
    font-size: 11px;
    color: var(--text-muted);
  }

  .search-error {
    font-size: 11px;
    color: var(--danger);
  }

  /* Player */
  .player-area {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 0;
    background: #000;
  }

  .video-player {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  .player-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: var(--text-muted);
  }

  .player-empty-icon {
    font-size: 40px;
    opacity: 0.3;
  }

  .player-empty p {
    font-size: 13px;
  }

  /* Transport controls */
  .transport {
    flex-shrink: 0;
    padding: 6px 12px;
    background: var(--bg-secondary);
    border-top: 1px solid var(--border);
  }

  .transport-buttons {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    margin-bottom: 6px;
  }

  .transport-buttons button {
    padding: 4px 10px;
    font-size: 12px;
    background: var(--bg-surface);
    border-radius: var(--radius-sm);
    min-width: 36px;
  }

  .transport-buttons button:disabled {
    opacity: 0.3;
    cursor: default;
  }

  .play-btn {
    font-size: 16px !important;
    min-width: 44px !important;
    padding: 4px 14px !important;
  }

  /* Speed */
  .speed-wrapper {
    position: relative;
    margin-left: 8px;
  }

  .speed-btn {
    font-size: 11px !important;
    padding: 4px 8px !important;
    min-width: 40px !important;
    color: var(--accent) !important;
  }

  .speed-menu {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 10;
    margin-bottom: 4px;
  }

  .speed-menu button {
    padding: 4px 12px !important;
    font-size: 11px !important;
    min-width: unset !important;
    white-space: nowrap;
  }

  .speed-menu button.active {
    background: var(--accent) !important;
    color: #111 !important;
  }

  /* Scrub bar */
  .scrub-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .scrub-bar {
    flex: 1;
    height: 4px;
    -webkit-appearance: none;
    appearance: none;
    background: var(--border);
    border-radius: 2px;
    outline: none;
    cursor: pointer;
  }

  .scrub-bar::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--accent);
    cursor: pointer;
  }

  .time-display {
    font-size: 11px;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
    white-space: nowrap;
    min-width: 90px;
    text-align: right;
  }

  /* Timeline section */
  .timeline-section {
    flex-shrink: 0;
    padding: 6px 12px 8px;
    background: var(--bg-primary);
    border-top: 1px solid var(--border);
  }

  .clip-download-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 4px;
  }

  .download-btn {
    padding: 5px 14px;
    font-size: 12px;
    background: var(--warning);
    color: #111;
    font-weight: 600;
    border-radius: var(--radius-sm);
  }

  .download-btn:hover {
    filter: brightness(1.1);
  }

  .download-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .download-error {
    font-size: 11px;
    color: var(--danger);
  }
</style>
```

- [ ] **Step 2: Commit**

```bash
git add src/lib/PlaybackPanel.svelte
git commit -m "feat: add PlaybackPanel with search, transport controls, scrub bar, and clip download"
```

---

### Task 4: Update FullscreenView with Live/Playback toggle

**Files:**
- Modify: `src/lib/FullscreenView.svelte`

- [ ] **Step 1: Rewrite `src/lib/FullscreenView.svelte`**

Replace the full contents:

```svelte
<script lang="ts">
  import { createEventDispatcher, onMount, onDestroy } from "svelte";
  import type { CameraStream } from "./types";
  import WebRtcPlayer from "./WebRtcPlayer.svelte";
  import PtzControls from "./PtzControls.svelte";
  import PlaybackPanel from "./PlaybackPanel.svelte";
  import { snapshot } from "./api";

  export let stream: CameraStream;

  const dispatch = createEventDispatcher<{ close: void }>();

  type Mode = "live" | "playback";

  let mode: Mode = "live";
  let showPtz = false;
  let useSubStream = false;
  let snapshotError = "";

  $: title = `${stream.device.name} — CH${stream.channel.number}${stream.channel.name ? " · " + stream.channel.name : ""}`;

  $: effectiveStreamName = useSubStream
    ? stream.streamName + "_sub"
    : stream.streamName;

  function close() {
    dispatch("close");
  }

  function setMode(m: Mode) {
    mode = m;
  }

  async function handleSnapshot() {
    snapshotError = "";
    try {
      const bytes: number[] = await snapshot(stream.device.id, stream.channel.number);
      const blob = new Blob([new Uint8Array(bytes)], { type: "image/jpeg" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${stream.streamName}_${Date.now()}.jpg`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      snapshotError = e instanceof Error ? e.message : "Snapshot failed";
      setTimeout(() => { snapshotError = ""; }, 3000);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }

  onMount(() => {
    window.addEventListener("keydown", handleKeydown);
  });

  onDestroy(() => {
    window.removeEventListener("keydown", handleKeydown);
  });
</script>

<div class="fullscreen-overlay" role="dialog" aria-modal="true" aria-label={title}>
  <!-- Top bar -->
  <div class="topbar">
    <button class="back-btn" on:click={close} title="Close (Esc)">
      &#x2190; Back
    </button>
    <span class="cam-title">{title}</span>
    <div class="actions">
      <!-- Mode toggle -->
      <div class="mode-toggle">
        <button class:active={mode === "live"} on:click={() => setMode("live")}>Live</button>
        <button class:active={mode === "playback"} on:click={() => setMode("playback")}>Playback</button>
      </div>

      {#if mode === "live"}
        {#if snapshotError}
          <span class="snap-error">{snapshotError}</span>
        {/if}
        <button on:click={handleSnapshot} title="Take Snapshot">
          &#x1F4F7; Snapshot
        </button>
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
    </div>
  </div>

  <!-- Content area -->
  <div class="content-area">
    {#if mode === "live"}
      <div class="video-area">
        <WebRtcPlayer streamName={effectiveStreamName} />
        {#if showPtz}
          <PtzControls deviceId={stream.device.id} channel={stream.channel.number} />
        {/if}
      </div>
    {:else}
      <PlaybackPanel device={stream.device} channel={stream.channel} />
    {/if}
  </div>
</div>

<style>
  .fullscreen-overlay {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: #000;
    display: flex;
    flex-direction: column;
  }

  /* Top bar */
  .topbar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    height: 48px;
  }

  .back-btn {
    padding: 6px 14px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 13px;
    border-radius: var(--radius-sm);
    flex-shrink: 0;
  }

  .back-btn:hover {
    background: var(--bg-hover);
  }

  .cam-title {
    flex: 1;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .actions button {
    padding: 6px 12px;
    font-size: 12px;
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
  }

  .actions button:hover {
    background: var(--bg-hover);
  }

  .actions button.active {
    background: var(--accent);
    color: #111;
  }

  .snap-error {
    color: var(--danger);
    font-size: 12px;
  }

  /* Mode toggle */
  .mode-toggle {
    display: flex;
    gap: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  .mode-toggle button {
    border-radius: 0;
    border: none;
    padding: 5px 14px;
    font-size: 12px;
    font-weight: 500;
    background: var(--bg-surface);
    color: var(--text-secondary);
  }

  .mode-toggle button.active {
    background: var(--accent);
    color: #111;
    font-weight: 600;
  }

  .mode-toggle button:hover:not(.active) {
    background: var(--bg-hover);
  }

  /* Content area */
  .content-area {
    flex: 1;
    overflow: hidden;
  }

  .video-area {
    width: 100%;
    height: 100%;
    position: relative;
    overflow: hidden;
  }
</style>
```

- [ ] **Step 2: Verify frontend compiles**

Run: `npm run check`
Expected: `0 ERRORS`

- [ ] **Step 3: Commit**

```bash
git add src/lib/FullscreenView.svelte
git commit -m "feat: add Live/Playback toggle to FullscreenView"
```

---

### Task 5: Build and verify

**Files:** None (verification only)

- [ ] **Step 1: Run Svelte type check**

Run: `npm run check`
Expected: `COMPLETED X FILES 0 ERRORS`

- [ ] **Step 2: Run Rust check**

Run: `cd src-tauri && cargo check`
Expected: `Finished` with no errors.

- [ ] **Step 3: Fix any issues and commit if needed**

```bash
git add -A
git commit -m "fix: resolve build errors from playback feature"
```
