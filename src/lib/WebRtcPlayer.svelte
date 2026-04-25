<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let videoEl: HTMLVideoElement;
  let status: Status = "connecting";
  let errorMsg = "";

  const GO2RTC = "http://localhost:1984";

  function connect() {
    status = "connecting";
    errorMsg = "";

    if (!videoEl) return;

    // Direct fMP4 stream from go2rtc — GStreamer in WebKitGTK handles playback
    videoEl.src = `${GO2RTC}/api/stream.mp4?src=${encodeURIComponent(streamName)}`;
    videoEl.load();
    videoEl.play().catch(() => {});
  }

  function handlePlaying() {
    status = "connected";
  }

  function handleLoadedData() {
    status = "connected";
  }

  function handleError() {
    status = "error";
    const err = videoEl?.error;
    errorMsg = err ? `Error ${err.code}: ${err.message || "Cannot play stream"}` : "Stream error";
  }

  function cleanup() {
    if (videoEl) {
      videoEl.pause();
      videoEl.removeAttribute("src");
      videoEl.load();
    }
  }

  function retry() {
    cleanup();
    setTimeout(connect, 100);
  }

  function handleClick(e: MouseEvent) {
    dispatch("click", e);
  }

  onMount(() => {
    connect();
  });

  onDestroy(() => {
    cleanup();
  });
</script>

<div class="player-wrapper">
  <!-- svelte-ignore a11y-media-has-caption -->
  <video
    bind:this={videoEl}
    {muted}
    autoplay
    playsinline
    on:playing={handlePlaying}
    on:loadeddata={handleLoadedData}
    on:error={handleError}
    on:click={handleClick}
  ></video>

  {#if status === "connecting"}
    <div class="overlay">
      <div class="spinner"></div>
      <span>Connecting…</span>
    </div>
  {:else if status === "error"}
    <div class="overlay error">
      <span class="error-icon">&#x26A0;</span>
      <span class="error-msg">{errorMsg}</span>
      <button class="retry-btn" on:click|stopPropagation={retry}>Retry</button>
    </div>
  {/if}
</div>

<style>
  .player-wrapper {
    position: relative;
    width: 100%;
    height: 100%;
    background: #000;
    overflow: hidden;
  }

  video {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    cursor: pointer;
  }

  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: rgba(0, 0, 0, 0.7);
    color: var(--text-primary);
    font-size: 13px;
    z-index: 1;
  }

  .overlay.error {
    background: rgba(0, 0, 0, 0.8);
  }

  .error-icon {
    font-size: 28px;
    color: var(--warning);
  }

  .error-msg {
    color: var(--text-secondary);
    text-align: center;
    max-width: 80%;
    font-size: 12px;
  }

  .retry-btn {
    margin-top: 4px;
    padding: 6px 18px;
    background: var(--accent);
    color: #111;
    border-radius: var(--radius-sm);
    font-size: 12px;
    font-weight: 600;
  }

  .retry-btn:hover {
    background: var(--accent-hover);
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
</style>
