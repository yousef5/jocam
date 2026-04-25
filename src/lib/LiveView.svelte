<script lang="ts">
  import { pagedStreams, gridLayout, currentPage, totalPages, devices, selectedDeviceFilter, gridSize } from "./stores";
  import type { GridLayout, CameraStream } from "./types";
  import CameraTile from "./CameraTile.svelte";
  import FullscreenView from "./FullscreenView.svelte";
  import { snapshot } from "./api";

  const layouts: GridLayout[] = ["2x2", "3x3", "4x4"];

  let fullscreenStream: CameraStream | null = null;

  $: cols = parseInt($gridLayout.split("x")[0]);

  function setLayout(l: GridLayout) {
    $gridLayout = l;
    $currentPage = 0;
  }

  function prevPage() {
    if ($currentPage > 0) $currentPage--;
  }

  function nextPage() {
    if ($currentPage < $totalPages - 1) $currentPage++;
  }

  async function handleSnapshot(stream: CameraStream) {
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
      console.error("Snapshot failed:", e);
    }
  }

  function handleFullscreen(stream: CameraStream) {
    fullscreenStream = stream;
  }

  function closeFullscreen() {
    fullscreenStream = null;
  }
</script>

<div class="live-view">
  <!-- Toolbar -->
  <div class="toolbar">
    <!-- Layout selector -->
    <div class="toolbar-group">
      {#each layouts as l}
        <button
          class="layout-btn"
          class:active={$gridLayout === l}
          on:click={() => setLayout(l)}
          title="{l} grid"
        >
          {l}
        </button>
      {/each}
    </div>

    <!-- Device filter -->
    <div class="toolbar-group">
      <select
        value={$selectedDeviceFilter ?? ""}
        on:change={(e) => {
          const v = e.currentTarget.value;
          $selectedDeviceFilter = v === "" ? null : v;
          $currentPage = 0;
        }}
      >
        <option value="">All Devices</option>
        {#each $devices as dev}
          <option value={dev.id}>{dev.name}</option>
        {/each}
      </select>
    </div>

    <!-- Spacer -->
    <div class="spacer"></div>

    <!-- Camera count -->
    <span class="cam-count">{$pagedStreams.length} / {$gridSize} cameras</span>

    <!-- Page navigation -->
    <div class="toolbar-group">
      <button on:click={prevPage} disabled={$currentPage === 0} title="Previous page">&#x276E;</button>
      <span class="page-info">{$currentPage + 1} / {$totalPages}</span>
      <button on:click={nextPage} disabled={$currentPage >= $totalPages - 1} title="Next page">&#x276F;</button>
    </div>
  </div>

  <!-- Grid -->
  {#if $pagedStreams.length === 0}
    <div class="empty-state">
      <div class="empty-icon">&#x1F4F9;</div>
      <p>No cameras available.</p>
      <p class="empty-sub">Add devices and detect channels first.</p>
    </div>
  {:else}
    <div
      class="grid"
      style="grid-template-columns: repeat({cols}, 1fr); grid-template-rows: repeat({cols}, 1fr);"
    >
      {#each $pagedStreams as stream (stream.streamName)}
        <CameraTile
          {stream}
          on:fullscreen={(e) => handleFullscreen(e.detail)}
          on:snapshot={(e) => handleSnapshot(e.detail)}
        />
      {/each}
      <!-- Fill remaining cells with empty placeholders -->
      {#each { length: $gridSize - $pagedStreams.length } as _, i}
        <div class="empty-cell" aria-hidden="true"></div>
      {/each}
    </div>
  {/if}
</div>

<!-- Fullscreen overlay (portal-like, rendered at this level) -->
{#if fullscreenStream}
  <FullscreenView stream={fullscreenStream} on:close={closeFullscreen} />
{/if}

<style>
  .live-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    gap: 0;
    overflow: hidden;
  }

  /* Toolbar */
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .toolbar-group {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .spacer {
    flex: 1;
  }

  .layout-btn {
    padding: 5px 10px;
    font-size: 12px;
    background: var(--bg-surface);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
  }

  .layout-btn.active {
    background: var(--accent);
    color: #111;
    font-weight: 600;
  }

  .cam-count {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .page-info {
    font-size: 12px;
    color: var(--text-primary);
    min-width: 40px;
    text-align: center;
  }

  /* Grid */
  .grid {
    flex: 1;
    display: grid;
    gap: 4px;
    padding: 4px;
    background: var(--bg-primary);
    overflow: hidden;
  }

  .empty-cell {
    background: var(--bg-secondary);
    border-radius: var(--radius-sm);
    border: 1px dashed var(--border);
  }

  /* Empty state */
  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    gap: 8px;
  }

  .empty-icon {
    font-size: 48px;
    margin-bottom: 8px;
  }

  .empty-state p {
    font-size: 15px;
    color: var(--text-secondary);
  }

  .empty-sub {
    font-size: 13px !important;
    color: var(--text-muted) !important;
  }
</style>
