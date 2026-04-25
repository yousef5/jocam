<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { startStream, stopStream } from "./api";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let imgEl: HTMLImageElement;
  let status: Status = "connecting";
  let errorMsg = "";
  let unlisten: UnlistenFn | null = null;

  async function connect() {
    status = "connecting";
    errorMsg = "";

    try {
      // Listen for frame events
      unlisten = await listen<{ name: string; data: string }>(
        "stream-frame",
        (event) => {
          if (event.payload.name !== streamName) return;
          if (imgEl) {
            imgEl.src = `data:image/jpeg;base64,${event.payload.data}`;
          }
          if (status === "connecting") status = "connected";
        }
      );

      // Tell backend to start the stream
      await startStream(streamName);

      // Timeout: if no frame arrives in 15s, show error
      setTimeout(() => {
        if (status === "connecting") {
          status = "error";
          errorMsg = "Connection timeout";
        }
      }, 15000);
    } catch (e: any) {
      status = "error";
      errorMsg = e?.message || e || "Failed to start stream";
    }
  }

  function cleanup() {
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
    stopStream(streamName).catch(() => {});
    if (imgEl) imgEl.src = "";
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
    on:click={handleClick}
    class:hidden={status !== "connected"}
  />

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

  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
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
