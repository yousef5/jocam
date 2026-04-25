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

    videoEl.src = `${GO2RTC}/api/stream.mp4?src=${encodeURIComponent(streamName)}`;
    videoEl.load();
  }

  function handlePlaying() {
    status = "connected";
  }

  function handleError() {
    status = "error";
    const err = videoEl?.error;
    if (err) {
      switch (err.code) {
        case MediaError.MEDIA_ERR_NETWORK:
          errorMsg = "Network error - check go2rtc";
          break;
        case MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED:
          errorMsg = "Stream not available";
          break;
        default:
          errorMsg = `Media error (${err.code})`;
      }
    } else {
      errorMsg = "Failed to load stream";
    }
  }

  function handleStalled() {
    // Give it a few seconds before showing error
    setTimeout(() => {
      if (videoEl && videoEl.readyState < 2 && status === "connecting") {
        status = "error";
        errorMsg = "Stream stalled";
      }
    }, 10000);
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
    connect();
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
    on:error={handleError}
    on:stalled={handleStalled}
    on:click={handleClick}
    class:clickable={true}
  ></video>

  {#if status === "connecting"}
    <div class="overlay connecting">
      <div class="spinner"></div>
      <span>Connecting…</span>
    </div>
  {:else if status === "error"}
    <div class="overlay error">
      <span class="error-icon">&#x26A0;</span>
      <span class="error-msg">{errorMsg || "Stream error"}</span>
      <button class="retry-btn" on:click={retry}>Retry</button>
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
    display: flex;
    align-items: center;
    justify-content: center;
  }

  video {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  video.clickable {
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
