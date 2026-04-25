<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let imgEl: HTMLImageElement;
  let status: Status = "connecting";
  let errorMsg = "";
  let interval: ReturnType<typeof setInterval> | null = null;
  let retryCount = 0;

  const GO2RTC = "http://localhost:1984";

  function connect() {
    status = "connecting";
    errorMsg = "";
    retryCount = 0;
    loadFrame();
    // Refresh at ~5 fps for grid view, fast enough for monitoring
    interval = setInterval(loadFrame, 200);
  }

  function loadFrame() {
    if (!imgEl) return;
    // Add timestamp to prevent caching
    imgEl.src = `${GO2RTC}/api/frame.jpeg?src=${encodeURIComponent(streamName)}&t=${Date.now()}`;
  }

  function handleLoad() {
    if (status !== "connected") {
      status = "connected";
    }
    retryCount = 0;
  }

  function handleError() {
    retryCount++;
    if (retryCount > 3) {
      status = "error";
      errorMsg = "Stream unavailable";
      stopInterval();
    }
  }

  function stopInterval() {
    if (interval) {
      clearInterval(interval);
      interval = null;
    }
  }

  function cleanup() {
    stopInterval();
    if (imgEl) {
      imgEl.src = "";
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
  <img
    bind:this={imgEl}
    alt={streamName}
    on:load={handleLoad}
    on:error={handleError}
    on:click={handleClick}
    class:clickable={true}
    class:hidden={status !== "connected"}
  />

  {#if status === "connecting"}
    <div class="overlay connecting">
      <div class="spinner"></div>
      <span>Connecting…</span>
    </div>
  {:else if status === "error"}
    <div class="overlay error">
      <span class="error-icon">&#x26A0;</span>
      <span class="error-msg">{errorMsg || "Stream error"}</span>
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
    display: flex;
    align-items: center;
    justify-content: center;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  img.clickable {
    cursor: pointer;
  }

  img.hidden {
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
