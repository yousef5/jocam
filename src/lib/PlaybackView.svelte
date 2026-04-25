<script lang="ts">
  import { devices } from "./stores";
  import { searchRecordings } from "./api";
  import type { Device, Recording } from "./types";
  import Timeline from "./Timeline.svelte";

  // ─── Device / Channel selection ──────────────────────────────────────────────

  let selectedDeviceId: string | null = null;
  let selectedChannel: number | null = null;
  let expandedDeviceId: string | null = null;

  $: selectedDevice = $devices.find((d) => d.id === selectedDeviceId) ?? null;

  function selectDevice(device: Device) {
    if (expandedDeviceId === device.id) {
      expandedDeviceId = null;
    } else {
      expandedDeviceId = device.id;
    }
  }

  function selectChannel(device: Device, ch: number) {
    selectedDeviceId = device.id;
    selectedChannel = ch;
    recordings = [];
    selectedRecording = null;
    searched = false;
  }

  // ─── Date picker & search ────────────────────────────────────────────────────

  function todayStr(): string {
    return new Date().toISOString().slice(0, 10);
  }

  let searchDate = todayStr();
  let searching = false;
  let searchError = "";
  let recordings: Recording[] = [];
  let searched = false;

  async function handleSearch() {
    if (!selectedDeviceId || selectedChannel === null) {
      searchError = "Select a device and channel first.";
      return;
    }
    searching = true;
    searchError = "";
    recordings = [];
    selectedRecording = null;
    try {
      const start = `${searchDate} 00:00:00`;
      const end = `${searchDate} 23:59:59`;
      recordings = await searchRecordings(selectedDeviceId, selectedChannel, start, end);
      searched = true;
    } catch (e: any) {
      searchError = String(e);
      searched = false;
    } finally {
      searching = false;
    }
  }

  // ─── Video player ────────────────────────────────────────────────────────────

  let selectedRecording: Recording | null = null;

  $: videoSrc = (() => {
    if (!selectedRecording || !selectedDevice) return "";
    const encoded = encodeURIComponent(selectedRecording.file_path);
    return `http://${selectedDevice.ip}/cgi-bin/RPC_Loadfile/${encoded}`;
  })();

  function playRecording(rec: Recording) {
    selectedRecording = rec;
  }

  // ─── Helpers ────────────────────────────────────────────────────────────────

  function formatTime(dt: string): string {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return dt;
    return d.toLocaleTimeString("en-US", { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  function formatSize(bytes: number): string {
    if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(1) + " MB";
    if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
    return bytes + " B";
  }

  function downloadUrl(rec: Recording, device: Device): string {
    const encoded = encodeURIComponent(rec.file_path);
    return `http://${device.ip}/cgi-bin/RPC_Loadfile/${encoded}`;
  }

  function channelLabel(ch: number, device: Device): string {
    const found = device.channels.find((c) => c.number === ch);
    return found?.name || `CH${ch}`;
  }
</script>

<div class="playback-view">
  <!-- ─── Left panel: device/channel tree ────────────────────────────────────── -->
  <aside class="sidebar">
    <div class="sidebar-header">Cameras</div>
    <div class="device-list">
      {#if $devices.length === 0}
        <div class="sidebar-empty">No devices</div>
      {:else}
        {#each $devices as device (device.id)}
          <div class="device-item">
            <!-- Device row -->
            <!-- svelte-ignore a11y-click-events-have-key-events -->
            <div
              class="device-row"
              class:active={selectedDeviceId === device.id}
              class:expanded={expandedDeviceId === device.id}
              on:click={() => selectDevice(device)}
              role="button"
              tabindex="0"
              on:keydown={(e) => e.key === "Enter" && selectDevice(device)}
            >
              <span class="chevron" class:open={expandedDeviceId === device.id}>&#x276F;</span>
              <span class="device-name">{device.name}</span>
              {#if device.channels.length > 0}
                <span class="ch-badge">{device.channels.filter((c) => c.enabled).length}</span>
              {/if}
            </div>

            <!-- Channel list -->
            {#if expandedDeviceId === device.id}
              <div class="channel-list">
                {#each device.channels.filter((c) => c.enabled) as ch}
                  <!-- svelte-ignore a11y-click-events-have-key-events -->
                  <div
                    class="channel-row"
                    class:active={selectedDeviceId === device.id && selectedChannel === ch.number}
                    on:click={() => selectChannel(device, ch.number)}
                    role="button"
                    tabindex="0"
                    on:keydown={(e) => e.key === "Enter" && selectChannel(device, ch.number)}
                  >
                    <span class="ch-icon">&#x1F4F7;</span>
                    <span>{ch.name || `CH${ch.number}`}</span>
                  </div>
                {:else}
                  <div class="no-channels">No enabled channels</div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  </aside>

  <!-- ─── Main area ───────────────────────────────────────────────────────────── -->
  <div class="main">
    <!-- Search bar -->
    <div class="search-bar">
      <div class="search-selection">
        {#if selectedDevice && selectedChannel !== null}
          <span class="sel-label">
            <span class="sel-device">{selectedDevice.name}</span>
            <span class="sel-sep">/</span>
            <span class="sel-ch">{channelLabel(selectedChannel, selectedDevice)}</span>
          </span>
        {:else}
          <span class="sel-placeholder">Select a camera from the left panel</span>
        {/if}
      </div>

      <input
        type="date"
        bind:value={searchDate}
        max={todayStr()}
        aria-label="Recording date"
      />

      <button
        class="primary"
        on:click={handleSearch}
        disabled={searching || !selectedDeviceId || selectedChannel === null}
      >
        {searching ? "Searching…" : "Search"}
      </button>

      {#if searched && !searching}
        <span class="result-count">
          {recordings.length} recording{recordings.length !== 1 ? "s" : ""}
        </span>
      {/if}

      {#if searchError}
        <span class="search-error">{searchError}</span>
      {/if}
    </div>

    <!-- Video player area -->
    <div class="player-area">
      {#if selectedRecording && selectedDevice}
        <div class="video-wrapper">
          <!-- svelte-ignore a11y-media-has-caption -->
          <video
            class="video-player"
            src={videoSrc}
            controls
            autoplay
          >
            Your browser does not support the video element.
          </video>
          <div class="rec-info">
            <span class="rec-label">Recording:</span>
            <span class="rec-time">{formatTime(selectedRecording.start_time)}</span>
            <span class="rec-sep">–</span>
            <span class="rec-time">{formatTime(selectedRecording.end_time)}</span>
            <span class="rec-size">{formatSize(selectedRecording.size)}</span>
          </div>
        </div>
      {:else}
        <div class="player-empty">
          <div class="player-empty-icon">&#x25B6;</div>
          <p>No recording selected</p>
          <p class="player-empty-sub">
            {#if !selectedDeviceId || selectedChannel === null}
              Select a camera then search for recordings
            {:else if !searched}
              Click Search to find recordings
            {:else}
              Click a recording segment or table row to play
            {/if}
          </p>
        </div>
      {/if}
    </div>

    <!-- Timeline -->
    <div class="timeline-section">
      <div class="section-label">24-Hour Timeline — {searchDate}</div>
      <Timeline
        {recordings}
        on:select={(e) => playRecording(e.detail)}
      />
    </div>

    <!-- Recordings table -->
    {#if recordings.length > 0}
      <div class="table-section">
        <div class="section-label">Recordings ({recordings.length})</div>
        <div class="table-container">
          <table>
            <thead>
              <tr>
                <th>#</th>
                <th>Start Time</th>
                <th>End Time</th>
                <th>Size</th>
                <th>Download</th>
              </tr>
            </thead>
            <tbody>
              {#each recordings as rec, i (rec.file_path)}
                <!-- svelte-ignore a11y-click-events-have-key-events -->
                <tr
                  class="rec-row"
                  class:playing={selectedRecording === rec}
                  on:click={() => playRecording(rec)}
                  role="button"
                  tabindex="0"
                  on:keydown={(e) => e.key === "Enter" && playRecording(rec)}
                  title="Click to play"
                >
                  <td class="row-num">{i + 1}</td>
                  <td class="mono">{formatTime(rec.start_time)}</td>
                  <td class="mono">{formatTime(rec.end_time)}</td>
                  <td class="size-cell">{formatSize(rec.size)}</td>
                  <td class="download-cell">
                    {#if selectedDevice}
                      <!-- svelte-ignore a11y-click-events-have-key-events -->
                      <a
                        href={downloadUrl(rec, selectedDevice)}
                        download
                        class="dl-btn"
                        on:click|stopPropagation
                        title="Download this recording"
                        aria-label="Download recording"
                      >
                        &#x2913;
                      </a>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {:else if searched && !searching}
      <div class="no-results">No recordings found for {searchDate}</div>
    {/if}
  </div>
</div>

<style>
  /* ─── Layout ─────────────────────────────────────────────────────────────── */
  .playback-view {
    display: flex;
    height: 100%;
    overflow: hidden;
    gap: 0;
  }

  /* ─── Sidebar ────────────────────────────────────────────────────────────── */
  .sidebar {
    width: 220px;
    min-width: 220px;
    flex-shrink: 0;
    background: var(--bg-secondary);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .sidebar-header {
    padding: 12px 14px 10px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .device-list {
    flex: 1;
    overflow-y: auto;
    padding: 4px 0;
  }

  .sidebar-empty {
    padding: 16px 14px;
    font-size: 12px;
    color: var(--text-muted);
  }

  /* Device row */
  .device-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    cursor: pointer;
    transition: background 0.12s;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .device-row:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .device-row.active {
    color: var(--accent);
  }

  .chevron {
    font-size: 10px;
    transition: transform 0.15s;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .device-name {
    flex: 1;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ch-badge {
    font-size: 10px;
    background: rgba(79, 195, 247, 0.12);
    color: var(--accent);
    border-radius: 10px;
    padding: 1px 6px;
    flex-shrink: 0;
  }

  /* Channel list */
  .channel-list {
    background: rgba(0, 0, 0, 0.15);
  }

  .channel-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 14px 7px 28px;
    cursor: pointer;
    font-size: 12px;
    color: var(--text-muted);
    transition: background 0.12s, color 0.12s;
  }

  .channel-row:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .channel-row.active {
    color: var(--accent);
    background: rgba(79, 195, 247, 0.06);
  }

  .ch-icon {
    font-size: 12px;
    flex-shrink: 0;
  }

  .no-channels {
    padding: 6px 28px;
    font-size: 11px;
    color: var(--text-muted);
  }

  /* ─── Main content ───────────────────────────────────────────────────────── */
  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* ─── Search bar ────────────────────────────────────────────────────────── */
  .search-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .search-selection {
    flex: 1;
    min-width: 160px;
    overflow: hidden;
  }

  .sel-label {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
  }

  .sel-device {
    font-weight: 600;
    color: var(--text-primary);
  }

  .sel-sep {
    color: var(--text-muted);
  }

  .sel-ch {
    color: var(--accent);
    font-weight: 500;
  }

  .sel-placeholder {
    font-size: 12px;
    color: var(--text-muted);
    font-style: italic;
  }

  .result-count {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .search-error {
    font-size: 12px;
    color: var(--danger);
    flex-basis: 100%;
  }

  /* ─── Video player ─────────────────────────────────────────────────────── */
  .player-area {
    flex: 1;
    background: #000;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    min-height: 0;
  }

  .video-wrapper {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .video-player {
    flex: 1;
    width: 100%;
    min-height: 0;
    object-fit: contain;
    background: #000;
    display: block;
  }

  .rec-info {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    background: rgba(0, 0, 0, 0.6);
    font-size: 12px;
    flex-shrink: 0;
  }

  .rec-label {
    color: var(--text-muted);
    text-transform: uppercase;
    font-size: 10px;
    letter-spacing: 0.5px;
  }

  .rec-time {
    color: var(--accent);
    font-family: "JetBrains Mono", monospace;
    font-variant-numeric: tabular-nums;
  }

  .rec-sep {
    color: var(--text-muted);
  }

  .rec-size {
    margin-left: auto;
    color: var(--text-muted);
    font-size: 11px;
  }

  /* Empty player */
  .player-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--text-muted);
  }

  .player-empty-icon {
    font-size: 48px;
    opacity: 0.3;
  }

  .player-empty p {
    font-size: 15px;
    color: var(--text-secondary);
  }

  .player-empty-sub {
    font-size: 12px !important;
    color: var(--text-muted) !important;
  }

  /* ─── Timeline section ──────────────────────────────────────────────────── */
  .timeline-section {
    flex-shrink: 0;
    padding: 8px 16px 4px;
    background: var(--bg-primary);
    border-top: 1px solid var(--border);
  }

  .section-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  /* ─── Table section ─────────────────────────────────────────────────────── */
  .table-section {
    flex-shrink: 0;
    max-height: 220px;
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border);
    background: var(--bg-primary);
    padding: 8px 16px 12px;
    overflow: hidden;
  }

  .table-container {
    flex: 1;
    overflow-y: auto;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  /* Row */
  .rec-row {
    cursor: pointer;
  }

  .rec-row.playing td {
    color: var(--accent);
    background: rgba(79, 195, 247, 0.06);
  }

  .rec-row:hover td {
    background: var(--bg-hover);
  }

  .row-num {
    color: var(--text-muted);
    font-size: 11px;
    width: 32px;
    text-align: center;
  }

  .mono {
    font-family: "JetBrains Mono", "Fira Code", monospace;
    font-size: 12px;
  }

  .size-cell {
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .download-cell {
    width: 40px;
    text-align: center;
  }

  .dl-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 18px;
    color: var(--text-muted);
    text-decoration: none;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    transition: color 0.12s, background 0.12s;
  }

  .dl-btn:hover {
    color: var(--accent);
    background: rgba(79, 195, 247, 0.1);
  }

  /* No results */
  .no-results {
    flex-shrink: 0;
    padding: 16px;
    text-align: center;
    font-size: 13px;
    color: var(--text-muted);
    border-top: 1px solid var(--border);
  }
</style>
