<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let containerEl: HTMLDivElement;
  let status: Status = "connecting";
  let errorMsg = "";
  let running = false;
  let retryCount = 0;

  // Double-buffer: load next frame in background, swap when ready
  let displayImg: HTMLImageElement;
  let bufferImg: HTMLImageElement;

  const GO2RTC = "http://localhost:1984";

  function connect() {
    status = "connecting";
    errorMsg = "";
    retryCount = 0;
    running = true;

    // Use sub stream for grid (faster, lower res)
    // The streamName already comes without _sub suffix
    displayImg = new Image();
    bufferImg = new Image();

    displayImg.style.cssText = "width:100%;height:100%;object-fit:contain;display:block;cursor:pointer;";
    displayImg.onclick = (e) => dispatch("click", e as MouseEvent);

    bufferImg.onload = onBufferLoad;
    bufferImg.onerror = onBufferError;

    // Append display image
    if (containerEl.querySelector("img")) {
      containerEl.querySelector("img")!.remove();
    }
    containerEl.insertBefore(displayImg, containerEl.firstChild);

    loadNext();
  }

  function loadNext() {
    if (!running) return;
    bufferImg.src = `${GO2RTC}/api/frame.jpeg?src=${encodeURIComponent(streamName)}&t=${Date.now()}`;
  }

  function onBufferLoad() {
    if (!running) return;

    // Swap: copy loaded buffer to display
    displayImg.src = bufferImg.src;

    if (status !== "connected") {
      status = "connected";
    }
    retryCount = 0;

    // Immediately load next frame
    requestAnimationFrame(loadNext);
  }

  function onBufferError() {
    if (!running) return;
    retryCount++;
    if (retryCount > 10) {
      status = "error";
      errorMsg = "Stream unavailable";
      running = false;
    } else {
      setTimeout(loadNext, 1000);
    }
  }

  function cleanup() {
    running = false;
    if (bufferImg) {
      bufferImg.onload = null;
      bufferImg.onerror = null;
      bufferImg.src = "";
    }
    if (displayImg) {
      displayImg.src = "";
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

<div class="player-wrapper" bind:this={containerEl}>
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
