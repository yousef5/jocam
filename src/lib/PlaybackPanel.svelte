<script lang="ts">
  import { searchRecordings, downloadClip, prepareRecording } from "./api";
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
      // Auto-play first recording
      if (recordings.length > 0) currentIndex = 0;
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
  let videoError = "";
  let videoSrc = "";
  let preparing = false;

  $: currentRecording = currentIndex >= 0 && currentIndex < recordings.length
    ? recordings[currentIndex] : null;

  // When currentRecording changes, prepare the video file via backend
  $: if (currentRecording) {
    loadRecording(currentRecording);
  } else {
    videoSrc = "";
  }

  async function loadRecording(rec: Recording) {
    preparing = true;
    videoError = "";
    videoSrc = "";
    try {
      const filename = await prepareRecording(device.id, rec.file_path);
      videoSrc = `playback://localhost/${encodeURIComponent(filename)}`;
    } catch (e: any) {
      videoError = String(e);
    } finally {
      preparing = false;
    }
  }

  // Current playback position as seconds-of-day (for timeline indicator)
  $: playbackPositionSeconds = (() => {
    if (!currentRecording) return -1;
    const recStart = toSecondsOfDay(currentRecording.start_time);
    return recStart + currentTime;
  })();

  function playRecordingAtTime(secondsOfDay: number) {
    // Find which recording contains this time
    for (let i = 0; i < recordings.length; i++) {
      const recStart = toSecondsOfDay(recordings[i].start_time);
      const recEnd = toSecondsOfDay(recordings[i].end_time);
      if (secondsOfDay >= recStart && secondsOfDay <= recEnd) {
        const offset = secondsOfDay - recStart;
        if (currentIndex === i) {
          // Same recording, just seek
          if (videoEl) videoEl.currentTime = offset;
        } else {
          currentIndex = i;
          setTimeout(() => {
            if (videoEl) videoEl.currentTime = offset;
          }, 300);
        }
        return;
      }
    }
    // If between recordings, play the nearest next one
    for (let i = 0; i < recordings.length; i++) {
      if (toSecondsOfDay(recordings[i].start_time) >= secondsOfDay) {
        currentIndex = i;
        return;
      }
    }
  }

  function prevRecording() {
    if (currentIndex > 0) currentIndex--;
  }

  function nextRecording() {
    if (currentIndex < recordings.length - 1) currentIndex++;
  }

  function togglePlay() {
    if (!videoEl) return;
    if (videoEl.paused) videoEl.play().catch(() => {});
    else videoEl.pause();
  }

  function skip(seconds: number) {
    if (!videoEl) return;
    const newTime = videoEl.currentTime + seconds;
    if (newTime < 0 && currentIndex > 0) {
      // Skip to end of previous recording
      currentIndex--;
      return;
    }
    if (newTime > (videoEl.duration || 0) && currentIndex < recordings.length - 1) {
      // Skip to next recording
      currentIndex++;
      return;
    }
    videoEl.currentTime = Math.max(0, Math.min(videoEl.duration || 0, newTime));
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

  function handlePlay() { isPlaying = true; videoError = ""; }
  function handlePause() { isPlaying = false; }

  // Auto-advance to next recording when current ends
  function handleEnded() {
    if (currentIndex < recordings.length - 1) {
      currentIndex++;
    } else {
      isPlaying = false;
    }
  }

  function handleVideoError() {
    videoError = "Video playback failed — device may be unreachable";
  }

  function formatDuration(secs: number): string {
    if (!isFinite(secs) || isNaN(secs)) return "00:00";
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }

  function toSecondsOfDay(dt: string): number {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  // --- Clip download ---
  let clipRange: { startSeconds: number; endSeconds: number } | null = null;
  let downloading = false;
  let downloadError = "";

  function handleClipChange(e: CustomEvent<{ startSeconds: number; endSeconds: number }>) {
    clipRange = e.detail;
  }

  async function handleDownloadClip() {
    if (!clipRange) return;

    // Find the recording that contains the clip start
    let targetRec: Recording | null = null;
    for (const rec of recordings) {
      const recStart = toSecondsOfDay(rec.start_time);
      const recEnd = toSecondsOfDay(rec.end_time);
      if (clipRange.startSeconds >= recStart && clipRange.startSeconds <= recEnd) {
        targetRec = rec;
        break;
      }
    }
    if (!targetRec) {
      downloadError = "No recording covers the clip start time";
      setTimeout(() => { downloadError = ""; }, 5000);
      return;
    }

    downloading = true;
    downloadError = "";

    try {
      const recStartSeconds = toSecondsOfDay(targetRec.start_time);
      const startOffset = Math.max(0, clipRange.startSeconds - recStartSeconds);
      const clipDuration = clipRange.endSeconds - clipRange.startSeconds;

      const bytes: number[] = await downloadClip(
        device.id,
        targetRec.file_path,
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

  function handleTimelineSeek(e: CustomEvent<number>) {
    playRecordingAtTime(e.detail);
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
    {#if currentRecording && videoSrc}
      <!-- svelte-ignore a11y-media-has-caption -->
      <video
        bind:this={videoEl}
        src={videoSrc}
        autoplay
        on:timeupdate={handleTimeUpdate}
        on:play={handlePlay}
        on:pause={handlePause}
        on:ended={handleEnded}
        on:error={handleVideoError}
        on:loadedmetadata={handleTimeUpdate}
        class="video-player"
      ></video>
    {/if}
    {#if preparing}
      <div class="video-loading-overlay">
        <div class="spinner"></div>
        <span>Loading recording...</span>
      </div>
    {/if}
    {#if videoError}
      <div class="video-error-overlay">
        <span>{videoError}</span>
        <button on:click={() => { videoError = ""; if (currentRecording) loadRecording(currentRecording); }}>Retry</button>
      </div>
    {/if}
    {#if !currentRecording && !preparing && !videoError}
      <div class="player-empty">
        <div class="player-empty-icon">&#x25B6;</div>
        <p>{recordings.length > 0 ? "Click timeline to play" : "Search for recordings to start"}</p>
      </div>
    {/if}
  </div>

  <!-- Transport controls -->
  <div class="transport">
    <div class="transport-buttons">
      <button on:click={prevRecording} disabled={currentIndex <= 0} title="Previous segment">&#x23EE;</button>
      <button on:click={() => skip(-30)} title="-30s">-30</button>
      <button on:click={() => skip(-10)} title="-10s">-10</button>
      <button class="play-btn" on:click={togglePlay} title={isPlaying ? "Pause" : "Play"}>
        {#if isPlaying}&#x23F8;{:else}&#x25B6;{/if}
      </button>
      <button on:click={() => skip(10)} title="+10s">+10</button>
      <button on:click={() => skip(30)} title="+30s">+30</button>
      <button on:click={nextRecording} disabled={currentIndex >= recordings.length - 1} title="Next segment">&#x23ED;</button>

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
      on:select={(e) => playRecordingAtTime(toSecondsOfDay(e.detail.start_time))}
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
          disabled={downloading}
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

  .player-area {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 0;
    background: #000;
    position: relative;
  }

  .video-player {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  .video-loading-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    background: rgba(0, 0, 0, 0.85);
    color: var(--text-secondary);
    font-size: 13px;
  }

  .spinner {
    width: 32px;
    height: 32px;
    border: 3px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .video-error-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: rgba(0, 0, 0, 0.85);
    color: var(--danger);
    font-size: 13px;
  }

  .video-error-overlay button {
    padding: 6px 16px;
    font-size: 12px;
    background: var(--bg-surface);
    color: var(--text-primary);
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
