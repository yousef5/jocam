<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let videoEl: HTMLVideoElement;
  let ws: WebSocket | null = null;
  let ms: MediaSource | null = null;
  let sb: SourceBuffer | null = null;
  let status: Status = "connecting";
  let errorMsg = "";
  let queue: ArrayBuffer[] = [];
  let appending = false;

  function connect() {
    status = "connecting";
    errorMsg = "";
    cleanup();

    try {
      const wsUrl = `ws://localhost:1984/api/ws?src=${encodeURIComponent(streamName)}`;
      ws = new WebSocket(wsUrl);
      ws.binaryType = "arraybuffer";

      ws.onopen = () => {
        // Request MSE stream from go2rtc
        ws!.send(JSON.stringify({ type: "mse" }));
      };

      ws.onmessage = (ev) => {
        if (typeof ev.data === "string") {
          // First text message contains codec info, e.g. "mse" or codec string
          const data = ev.data;
          if (data.startsWith("mse")) {
            // Parse codec from mse message: "mse codec" or just setup MediaSource
            const codec = data.includes(" ") ? data.split(" ").slice(1).join(" ") : "";
            setupMediaSource(codec);
          }
        } else if (ev.data instanceof ArrayBuffer) {
          appendBuffer(ev.data);
        }
      };

      ws.onerror = () => {
        status = "error";
        errorMsg = "WebSocket connection failed";
      };

      ws.onclose = () => {
        if (status === "connecting") {
          status = "error";
          errorMsg = "Connection closed";
        }
      };
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
      status = "error";
    }
  }

  function setupMediaSource(codec: string) {
    ms = new MediaSource();
    videoEl.src = URL.createObjectURL(ms);

    ms.addEventListener("sourceopen", () => {
      try {
        // Use codec from go2rtc or fallback
        const mimeType = codec
          ? `video/mp4; codecs="${codec}"`
          : 'video/mp4; codecs="avc1.640028"';

        // Try the provided codec, fall back to a basic one
        if (MediaSource.isTypeSupported(mimeType)) {
          sb = ms!.addSourceBuffer(mimeType);
        } else {
          sb = ms!.addSourceBuffer('video/mp4; codecs="avc1.42E01E"');
        }

        sb.mode = "segments";
        sb.addEventListener("updateend", flushQueue);
        status = "connected";
      } catch (e) {
        errorMsg = e instanceof Error ? e.message : String(e);
        status = "error";
      }
    });
  }

  function appendBuffer(data: ArrayBuffer) {
    if (!sb) return;
    queue.push(data);
    flushQueue();
  }

  function flushQueue() {
    if (!sb || appending || queue.length === 0) return;
    if (sb.updating) return;

    appending = true;
    const buf = queue.shift()!;
    try {
      sb.appendBuffer(buf);
    } catch (e) {
      // QuotaExceededError — remove old data
      if (sb.buffered.length > 0) {
        const start = sb.buffered.start(0);
        const end = sb.buffered.end(sb.buffered.length - 1);
        if (end - start > 30) {
          try {
            sb.remove(start, end - 10);
          } catch (_) {}
        }
      }
      queue.unshift(buf);
    }
    appending = false;
  }

  function cleanup() {
    if (ws) {
      ws.onopen = null;
      ws.onmessage = null;
      ws.onerror = null;
      ws.onclose = null;
      ws.close();
      ws = null;
    }
    if (sb) {
      try { sb.abort(); } catch (_) {}
      sb = null;
    }
    if (ms && ms.readyState === "open") {
      try { ms.endOfStream(); } catch (_) {}
    }
    ms = null;
    queue = [];
    appending = false;
    if (videoEl) {
      videoEl.src = "";
    }
  }

  function retry() {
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
