<script lang="ts">
  import { pagedStreams, gridLayout, currentPage, totalPages, gridSize } from "./stores";
  import { GRID_CONFIGS } from "./types";
  import type { GridLayout, CameraStream } from "./types";
  import CameraTile from "./CameraTile.svelte";
  import FullscreenView from "./FullscreenView.svelte";
  import DeviceTree from "./DeviceTree.svelte";
  import { snapshot } from "./api";

  const gridSizes: GridLayout[] = [1, 2, 4, 8, 16, 32];

  let fullscreenStream: CameraStream | null = null;

  $: config = GRID_CONFIGS[$gridLayout];

  // Clamp page when selection or grid size changes
  $: if ($currentPage >= $totalPages) $currentPage = Math.max(0, $totalPages - 1);

  function setLayout(size: GridLayout) {
    $gridLayout = size;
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
  <!-- Device tree sidebar -->
  <DeviceTree on:fullscreen={(e) => handleFullscreen(e.detail)} />

  <!-- Main grid area -->
  <div class="grid-area">
    <!-- Toolbar -->
    <div class="toolbar">
      <div class="toolbar-group">
        {#each gridSizes as size}
          <button
            class="layout-btn"
            class:active={$gridLayout === size}
            on:click={() => setLayout(size)}
            title="{size} cameras"
          >
            {size}
          </button>
        {/each}
      </div>

      <div class="spacer"></div>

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
        <p>No channels selected.</p>
        <p class="empty-sub">Check channels in the device tree to start viewing.</p>
      </div>
    {:else}
      <div
        class="grid"
        style="grid-template-columns: repeat({config.cols}, 1fr); grid-template-rows: repeat({config.rows}, 1fr);"
      >
        {#each $pagedStreams as stream (stream.streamName)}
          <CameraTile
            {stream}
            on:fullscreen={(e) => handleFullscreen(e.detail)}
            on:snapshot={(e) => handleSnapshot(e.detail)}
          />
        {/each}
        {#each { length: $gridSize - $pagedStreams.length } as _}
          <div class="empty-cell" aria-hidden="true"></div>
        {/each}
      </div>
    {/if}
  </div>
</div>

{#if fullscreenStream}
  <FullscreenView stream={fullscreenStream} on:close={closeFullscreen} />
{/if}

<style>
  .live-view {
    display: flex;
    height: 100%;
    width: 100%;
    overflow: hidden;
  }

  .grid-area {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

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

  .spacer { flex: 1; }

  .layout-btn {
    padding: 5px 10px;
    font-size: 12px;
    background: var(--bg-surface);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    min-width: 32px;
    text-align: center;
  }

  .layout-btn.active {
    background: var(--accent);
    color: #111;
    font-weight: 600;
  }

  .page-info {
    font-size: 12px;
    color: var(--text-primary);
    min-width: 40px;
    text-align: center;
  }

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

  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    gap: 8px;
  }

  .empty-icon { font-size: 48px; margin-bottom: 8px; }

  .empty-state p { font-size: 15px; color: var(--text-secondary); }

  .empty-sub { font-size: 13px !important; color: var(--text-muted) !important; }
</style>
