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

  const PLAYBACK_SERVER = "http://127.0.0.1:9081";

  $: videoSrc = (() => {
    if (!currentRecording) return "";
    const encodedPath = encodeURIComponent(currentRecording.file_path);
    const encodedId = encodeURIComponent(device.id);
    return `${PLAYBACK_SERVER}/playback?device_id=${encodedId}&file_path=${encodedPath}`;
  })();

  // Current playback position as seconds-of-day (for timeline indicator)
  $: playbackPositionSeconds = (() => {
    if (!currentRecording) return -1;
    const recStart = toSecondsOfDay(currentRecording.start_time);
    return recStart + currentTime;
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

  function handleTimelineSeek(e: CustomEvent<number>) {
    const targetSecondsOfDay = e.detail;
    // Find which recording contains this time
    for (let i = 0; i < recordings.length; i++) {
      const recStart = toSecondsOfDay(recordings[i].start_time);
      const recEnd = toSecondsOfDay(recordings[i].end_time);
      if (targetSecondsOfDay >= recStart && targetSecondsOfDay <= recEnd) {
        currentIndex = i;
        // Wait for video to load, then seek within it
        const offset = targetSecondsOfDay - recStart;
        setTimeout(() => {
          if (videoEl) videoEl.currentTime = offset;
        }, 200);
        return;
      }
    }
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
      {playbackPositionSeconds}
      on:select={(e) => playRecording(e.detail)}
      on:clip={handleClipChange}
      on:seek={handleTimelineSeek}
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
