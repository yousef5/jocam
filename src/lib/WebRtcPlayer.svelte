<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let videoEl: HTMLVideoElement;
  let status: Status = "connecting";
  let errorMsg = "";
  let ws: WebSocket | null = null;
  let ms: MediaSource | null = null;
  let sb: SourceBuffer | null = null;
  let queue: ArrayBuffer[] = [];

  const GO2RTC = "localhost:1984";

  function connect() {
    status = "connecting";
    errorMsg = "";
    cleanup();

    // Check if MSE is available
    if (typeof MediaSource === "undefined") {
      status = "error";
      errorMsg = "MediaSource not supported in this webview";
      return;
    }

    try {
      ws = new WebSocket(`ws://${GO2RTC}/api/ws?src=${encodeURIComponent(streamName)}`);
      ws.binaryType = "arraybuffer";

      ws.onopen = () => {
        // Request MP4 via MSE
        ws!.send(JSON.stringify({ type: "mse" }));
      };

      ws.onmessage = (ev) => {
        if (typeof ev.data === "string") {
          // First message: {"type":"mse","value":"video/mp4; codecs=\"avc1.4D0029\""}
          try {
            const msg = JSON.parse(ev.data);
            if (msg.type === "mse" && msg.value) {
              initMSE(msg.value);
            }
          } catch (_) {}
        } else if (ev.data instanceof ArrayBuffer && sb) {
          pushBuffer(ev.data);
        }
      };

      ws.onerror = () => {
        if (status !== "connected") {
          status = "error";
          errorMsg = "Connection failed";
        }
      };

      ws.onclose = () => {
        if (status === "connecting") {
          status = "error";
          errorMsg = "Connection closed";
        }
      };
    } catch (e: any) {
      status = "error";
      errorMsg = e.message || "Failed to connect";
    }
  }

  function initMSE(mimeType: string) {
    // mimeType comes as full MIME: 'video/mp4; codecs="avc1.4D0029"'
    ms = new MediaSource();
    videoEl.src = URL.createObjectURL(ms);

    ms.addEventListener("sourceopen", () => {
      try {
        if (MediaSource.isTypeSupported(mimeType)) {
          sb = ms!.addSourceBuffer(mimeType);
        } else {
          sb = ms!.addSourceBuffer('video/mp4; codecs="avc1.42E01E"');
        }
        sb.mode = "segments";
        sb.addEventListener("updateend", flushQueue);
        status = "connected";
      } catch (e: any) {
        status = "error";
        errorMsg = e.message || "Codec not supported";
      }
    });
  }

  function pushBuffer(data: ArrayBuffer) {
    queue.push(data);
    flushQueue();
  }

  function flushQueue() {
    if (!sb || sb.updating || queue.length === 0) return;

    try {
      sb.appendBuffer(queue.shift()!);
    } catch (e) {
      // QuotaExceeded — trim old data
      if (sb.buffered.length > 0) {
        const end = sb.buffered.end(sb.buffered.length - 1);
        const start = sb.buffered.start(0);
        if (end - start > 20) {
          try { sb.remove(start, end - 5); } catch (_) {}
        }
      }
    }

    // Keep latency low — skip to live edge
    if (videoEl && sb && sb.buffered.length > 0) {
      const end = sb.buffered.end(sb.buffered.length - 1);
      if (end - videoEl.currentTime > 2) {
        videoEl.currentTime = end - 0.5;
      }
    }
  }

  function cleanup() {
    if (ws) {
      ws.onopen = null;
      ws.onmessage = null;
      ws.onerror = null;
      ws.onclose = null;
      if (ws.readyState < 2) ws.close();
      ws = null;
    }
    queue = [];
    if (sb) {
      try { sb.abort(); } catch (_) {}
      sb = null;
    }
    if (ms && ms.readyState === "open") {
      try { ms.endOfStream(); } catch (_) {}
    }
    ms = null;
    if (videoEl) {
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
