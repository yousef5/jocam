<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { CameraStream } from "./types";
  import WebRtcPlayer from "./WebRtcPlayer.svelte";

  export let stream: CameraStream;

  const dispatch = createEventDispatcher<{
    fullscreen: CameraStream;
    snapshot: CameraStream;
  }>();

  let contextMenuVisible = false;
  let useSubStream = false;

  $: effectiveStream = useSubStream
    ? { ...stream, streamName: stream.streamName + "_sub" }
    : stream;

  function handleClick() {
    dispatch("fullscreen", stream);
  }

  function handleContextMenu(e: MouseEvent) {
    e.preventDefault();
    contextMenuVisible = true;
  }

  function closeMenu() {
    contextMenuVisible = false;
  }

  function onSnapshot() {
    closeMenu();
    dispatch("snapshot", stream);
  }

  function onToggleStream() {
    useSubStream = !useSubStream;
    closeMenu();
  }

  function onFullscreen() {
    closeMenu();
    dispatch("fullscreen", stream);
  }
</script>

<!-- svelte-ignore a11y-no-static-element-interactions -->
<div
  class="tile"
  on:contextmenu={handleContextMenu}
  on:click={handleClick}
  role="button"
  tabindex="0"
  on:keydown={(e) => e.key === "Enter" && handleClick()}
>
  <WebRtcPlayer streamName={effectiveStream.streamName} on:click={handleClick} />

  <div class="label">
    <span class="device-name">{stream.device.name}</span>
    <span class="channel-name">CH{stream.channel.number}{stream.channel.name ? " – " + stream.channel.name : ""}</span>
  </div>

  {#if contextMenuVisible}
    <!-- svelte-ignore a11y-no-static-element-interactions -->
    <div
      class="menu-backdrop"
      on:click|self={closeMenu}
      on:contextmenu|preventDefault={closeMenu}
      role="presentation"
    >
      <div class="context-menu">
        <button on:click|stopPropagation={onSnapshot}>
          <span class="menu-icon">&#x1F4F7;</span> Snapshot
        </button>
        <button on:click|stopPropagation={onToggleStream}>
          <span class="menu-icon">&#x21C4;</span>
          {useSubStream ? "Switch to Main" : "Switch to Sub"}
        </button>
        <button on:click|stopPropagation={onFullscreen}>
          <span class="menu-icon">&#x26F6;</span> Full Screen
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .tile {
    position: relative;
    width: 100%;
    height: 100%;
    background: #000;
    border-radius: var(--radius-sm);
    overflow: hidden;
    cursor: pointer;
    border: 1px solid var(--border);
  }

  .tile:hover {
    border-color: var(--accent);
  }

  .label {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    padding: 6px 8px;
    background: linear-gradient(transparent, rgba(0, 0, 0, 0.8));
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11px;
    pointer-events: none;
  }

  .device-name {
    color: var(--text-primary);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .channel-name {
    color: var(--text-secondary);
    white-space: nowrap;
    margin-left: 6px;
    flex-shrink: 0;
  }

  /* Context menu */
  .menu-backdrop {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10;
  }

  .context-menu {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 6px 0;
    min-width: 160px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    display: flex;
    flex-direction: column;
  }

  .context-menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 10px 16px;
    text-align: left;
    background: transparent;
    color: var(--text-primary);
    font-size: 13px;
    border-radius: 0;
  }

  .context-menu button:hover {
    background: var(--bg-hover);
  }

  .menu-icon {
    font-size: 15px;
    min-width: 18px;
    text-align: center;
  }
</style>
