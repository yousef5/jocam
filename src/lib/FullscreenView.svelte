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
