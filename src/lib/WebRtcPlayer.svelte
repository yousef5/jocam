<script lang="ts">
  import { onMount, onDestroy, createEventDispatcher } from "svelte";

  export let streamName: string;
  export let muted: boolean = true;

  const dispatch = createEventDispatcher<{ click: MouseEvent }>();

  type Status = "connecting" | "connected" | "error";

  let videoEl: HTMLVideoElement;
  let pc: RTCPeerConnection | null = null;
  let status: Status = "connecting";
  let errorMsg = "";

  async function connect() {
    status = "connecting";
    errorMsg = "";

    try {
      pc = new RTCPeerConnection({ bundlePolicy: "max-bundle" });

      pc.addTransceiver("video", { direction: "recvonly" });
      pc.addTransceiver("audio", { direction: "recvonly" });

      pc.ontrack = (evt) => {
        if (videoEl && evt.streams[0]) {
          videoEl.srcObject = evt.streams[0];
        }
      };

      const offer = await pc.createOffer();
      await pc.setLocalDescription(offer);

      // Wait for ICE gathering (max 3 seconds)
      await new Promise<void>((resolve) => {
        const timer = setTimeout(resolve, 3000);
        pc!.onicegatheringstatechange = () => {
          if (pc!.iceGatheringState === "complete") {
            clearTimeout(timer);
            resolve();
          }
        };
        if (pc!.iceGatheringState === "complete") {
          clearTimeout(timer);
          resolve();
        }
      });

      const sdp = pc.localDescription!.sdp;

      const response = await fetch(
        `http://localhost:1984/api/webrtc?src=${encodeURIComponent(streamName)}`,
        {
          method: "POST",
          headers: { "Content-Type": "application/sdp" },
          body: sdp,
        }
      );

      if (!response.ok) {
        throw new Error(`go2rtc responded ${response.status}: ${response.statusText}`);
      }

      const answerSdp = await response.text();
      await pc.setRemoteDescription({ type: "answer", sdp: answerSdp });

      status = "connected";
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
      status = "error";
      cleanup();
    }
  }

  function cleanup() {
    if (pc) {
      pc.close();
      pc = null;
    }
    if (videoEl) {
      videoEl.srcObject = null;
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

  /* Spinner */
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
