<script lang="ts">
  import { onDestroy } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { searchRecordings, downloadClip, startPlayback, stopPlayback } from "./api";
  import type { Device, Channel, Recording } from "./types";
  import PlaybackTimeline from "./PlaybackTimeline.svelte";

  export let device: Device;
  export let channel: Channel;

  const PLAYBACK_ID = `playback_${device.id}_${channel.number}`;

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
    stopCurrentPlayback();
    try {
      const start = `${searchDate} ${startTime}:00`;
      const end = `${searchDate} ${endTime}:59`;
      recordings = await searchRecordings(device.id, channel.number, start, end);
      // Auto-play from first recording
      if (recordings.length > 0) {
        playFromTime(toSecondsOfDay(recordings[0].start_time));
      }
    } catch (e: any) {
      searchError = String(e);
    } finally {
      searching = false;
    }
  }

  // --- Playback state ---
  let imgEl: HTMLImageElement;
  let playing = false;
  let playbackError = "";
  let unlisten: UnlistenFn | null = null;
  let currentPlaybackSeconds = -1; // seconds of day being played
  let frameCount = 0;

  // Track which recording we're currently in
  $: currentRecording = (() => {
    if (currentPlaybackSeconds < 0) return null;
    for (const rec of recordings) {
      const s = toSecondsOfDay(rec.start_time);
      const e = toSecondsOfDay(rec.end_time);
      if (currentPlaybackSeconds >= s && currentPlaybackSeconds <= e) return rec;
    }
    return null;
  })();

  // Estimate playback position: start time + elapsed frames / 12fps
  let playbackStartSeconds = -1;
  let playbackStartedAt = 0;

  function updatePlaybackPosition() {
    if (!playing || playbackStartSeconds < 0) return;
    const elapsed = (Date.now() - playbackStartedAt) / 1000;
    currentPlaybackSeconds = playbackStartSeconds + elapsed;
    requestAnimationFrame(updatePlaybackPosition);
  }

  async function playFromTime(secondsOfDay: number) {
    stopCurrentPlayback();
    playbackError = "";
    frameCount = 0;

    // Find which recording covers this time (or the next available)
    let targetStart = secondsOfDay;
    let targetEnd = -1;

    for (const rec of recordings) {
      const s = toSecondsOfDay(rec.start_time);
      const e = toSecondsOfDay(rec.end_time);
      if (targetStart >= s && targetStart <= e) {
        targetEnd = e;
        break;
      }
      if (s > targetStart) {
        // Gap — jump to next recording start
        targetStart = s;
        targetEnd = e;
        break;
      }
    }

    // Extend to cover subsequent recordings (play continuously)
    if (targetEnd > 0) {
      for (const rec of recordings) {
        const e = toSecondsOfDay(rec.end_time);
        if (e > targetEnd) targetEnd = e;
      }
    }

    if (targetEnd < 0) return;

    const startStr = secondsToRtspTime(searchDate, targetStart);
    const endStr = secondsToRtspTime(searchDate, targetEnd);

    playbackStartSeconds = targetStart;
    playbackStartedAt = Date.now();
    currentPlaybackSeconds = targetStart;

    try {
      unlisten = await listen<{ name: string; data: string }>(
        "stream-frame",
        (event) => {
          if (event.payload.name !== PLAYBACK_ID) return;
          if (imgEl) {
            imgEl.src = `data:image/jpeg;base64,${event.payload.data}`;
          }
          frameCount++;
          if (!playing && frameCount >= 1) {
            playing = true;
            requestAnimationFrame(updatePlaybackPosition);
          }
        }
      );

      await startPlayback(PLAYBACK_ID, device.id, channel.number, startStr, endStr);
      playing = true;
      requestAnimationFrame(updatePlaybackPosition);
    } catch (e: any) {
      playbackError = String(e);
    }
  }

  function stopCurrentPlayback() {
    playing = false;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
    stopPlayback(PLAYBACK_ID).catch(() => {});
  }

  function handleTimelineSeek(e: CustomEvent<number>) {
    playFromTime(e.detail);
  }

  function handleTimelineSelect(e: CustomEvent<Recording>) {
    playFromTime(toSecondsOfDay(e.detail.start_time));
  }

  function skip(seconds: number) {
    if (currentPlaybackSeconds < 0) return;
    playFromTime(Math.max(0, currentPlaybackSeconds + seconds));
  }

  // --- Helpers ---
  function toSecondsOfDay(dt: string): number {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  function secondsToRtspTime(date: string, seconds: number): string {
    const h = Math.floor(seconds / 3600) % 24;
    const m = Math.floor((seconds % 3600) / 60);
    const s = Math.floor(seconds % 60);
    return `${date.replace(/-/g, "_")}_${String(h).padStart(2, "0")}_${String(m).padStart(2, "0")}_${String(s).padStart(2, "0")}`;
  }

  function formatTime(seconds: number): string {
    if (seconds < 0) return "--:--:--";
    const h = Math.floor(seconds / 3600) % 24;
    const m = Math.floor((seconds % 3600) / 60);
    const s = Math.floor(seconds % 60);
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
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
    let targetRec: Recording | null = null;
    for (const rec of recordings) {
      const s = toSecondsOfDay(rec.start_time);
      const e = toSecondsOfDay(rec.end_time);
      if (clipRange.startSeconds >= s && clipRange.startSeconds <= e) {
        targetRec = rec;
        break;
      }
    }
    if (!targetRec) return;

    downloading = true;
    downloadError = "";
    try {
      const recStart = toSecondsOfDay(targetRec.start_time);
      const offset = Math.max(0, clipRange.startSeconds - recStart);
      const dur = clipRange.endSeconds - clipRange.startSeconds;
      const bytes: number[] = await downloadClip(device.id, targetRec.file_path, offset, dur);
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

  // --- Keyboard shortcuts ---
  function handleKeydown(e: KeyboardEvent) {
    if (e.target instanceof HTMLInputElement) return;
    switch (e.key) {
      case "ArrowLeft": skip(-10); break;
      case "ArrowRight": skip(10); break;
    }
  }

  // --- Cleanup ---
  onDestroy(() => {
    stopCurrentPlayback();
  });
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

  <!-- Playback view -->
  <div class="player-area">
    <img
      bind:this={imgEl}
      alt="Playback"
      class:hidden={!playing}
    />
    {#if playbackError}
      <div class="overlay error">
        <span>{playbackError}</span>
        <button on:click={() => { playbackError = ""; if (currentPlaybackSeconds >= 0) playFromTime(currentPlaybackSeconds); }}>Retry</button>
      </div>
    {:else if !playing}
      <div class="overlay">
        {#if recordings.length > 0}
          <span>Click timeline to play</span>
        {:else}
          <div class="empty-icon">&#x25B6;</div>
          <span>Search for recordings to start</span>
        {/if}
      </div>
    {/if}
  </div>

  <!-- Transport controls -->
  <div class="transport">
    <div class="transport-buttons">
      <button on:click={() => skip(-30)} title="-30s">-30</button>
      <button on:click={() => skip(-10)} title="-10s">-10</button>
      <button on:click={() => { if (playing) stopCurrentPlayback(); else if (currentPlaybackSeconds >= 0) playFromTime(currentPlaybackSeconds); }} title={playing ? "Stop" : "Play"} class="play-btn">
        {#if playing}&#x23F9;{:else}&#x25B6;{/if}
      </button>
      <button on:click={() => skip(10)} title="+10s">+10</button>
      <button on:click={() => skip(30)} title="+30s">+30</button>
    </div>

    <div class="time-display">
      {formatTime(currentPlaybackSeconds)}
    </div>
  </div>

  <!-- Timeline -->
  <div class="timeline-section">
    <PlaybackTimeline
      {recordings}
      {currentRecording}
      playbackPositionSeconds={currentPlaybackSeconds}
      on:select={handleTimelineSelect}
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

  .time-sep { color: var(--text-muted); font-size: 12px; }
  .result-count { font-size: 11px; color: var(--text-muted); }
  .search-error { font-size: 11px; color: var(--danger); }

  .player-area {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 0;
    background: #000;
    position: relative;
    overflow: hidden;
  }

  .player-area img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  .player-area img.hidden {
    visibility: hidden;
  }

  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: rgba(0, 0, 0, 0.8);
    color: var(--text-secondary);
    font-size: 13px;
  }

  .overlay.error {
    color: var(--danger);
  }

  .overlay button {
    padding: 6px 16px;
    font-size: 12px;
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .empty-icon { font-size: 40px; opacity: 0.3; }

  .transport {
    flex-shrink: 0;
    padding: 6px 12px;
    background: var(--bg-secondary);
    border-top: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .transport-buttons {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }

  .transport-buttons button {
    padding: 4px 10px;
    font-size: 12px;
    background: var(--bg-surface);
    border-radius: var(--radius-sm);
    min-width: 36px;
  }

  .play-btn {
    font-size: 16px !important;
    min-width: 44px !important;
    padding: 4px 14px !important;
  }

  .time-display {
    font-size: 12px;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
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

  .download-btn:hover { filter: brightness(1.1); }
  .download-btn:disabled { opacity: 0.5; cursor: default; }
  .download-error { font-size: 11px; color: var(--danger); }
</style>
