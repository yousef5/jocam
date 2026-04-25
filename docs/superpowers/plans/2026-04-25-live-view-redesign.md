# Live View Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the flat camera grid with a sidebar device tree that has channel checkboxes, thumbnails, inline rename, and a configurable NxN video grid.

**Architecture:** A new `DeviceTree.svelte` component renders the left panel with devices/channels. The existing `LiveView.svelte` is restructured into a horizontal flex layout (tree + grid). Stores are updated to track selected channels and use numeric grid sizes. Existing `CameraTile`, `WebRtcPlayer`, and `FullscreenView` remain unchanged.

**Tech Stack:** Svelte 4 (component syntax with `export let`), TypeScript, Tauri IPC (`invoke`), existing CSS variables from `app.css`.

---

## File Structure

| File | Action | Responsibility |
|------|--------|----------------|
| `src/lib/types.ts` | Modify | Change `GridLayout` to numeric type, add `GridSizeConfig` |
| `src/lib/stores.ts` | Modify | New stores (`selectedChannels`, `expandedDevices`), update derived stores, remove `selectedDeviceFilter` |
| `src/lib/DeviceTree.svelte` | Create | Device tree panel: device groups, channel rows, checkboxes, thumbnails, inline rename |
| `src/lib/LiveView.svelte` | Modify | Horizontal layout (tree + grid), new grid toolbar, remove old device filter |

---

### Task 1: Update types and stores

**Files:**
- Modify: `src/lib/types.ts:54-55` (GridLayout type)
- Modify: `src/lib/stores.ts` (full rewrite of stores)

- [ ] **Step 1: Update `GridLayout` type in `types.ts`**

Replace the string union with a numeric union and add a grid config lookup:

```typescript
// In src/lib/types.ts — replace the GridLayout line and add GridSizeConfig

export type GridLayout = 1 | 2 | 4 | 8 | 16 | 32;

export interface GridSizeConfig {
  cols: number;
  rows: number;
}

export const GRID_CONFIGS: Record<GridLayout, GridSizeConfig> = {
  1:  { cols: 1, rows: 1 },
  2:  { cols: 2, rows: 1 },
  4:  { cols: 2, rows: 2 },
  8:  { cols: 4, rows: 2 },
  16: { cols: 4, rows: 4 },
  32: { cols: 8, rows: 4 },
};
```

- [ ] **Step 2: Rewrite `stores.ts`**

Replace the full contents of `src/lib/stores.ts`:

```typescript
import { writable, derived } from "svelte/store";
import type { Device, View, GridLayout, CameraStream } from "./types";

export const devices = writable<Device[]>([]);
export const currentView = writable<View>("live");
export const gridLayout = writable<GridLayout>(4);
export const currentPage = writable(0);
export const selectedChannels = writable<Set<string>>(new Set());
export const expandedDevices = writable<Set<string>>(new Set());

// Build stream name from device + channel (same logic as backend)
function buildStreamName(device: Device, channel: { number: number }): string {
  return `${device.name.toLowerCase().replace(/ /g, "_").replace(/[()+ ]/g, "")}_ch${channel.number}`;
}

export { buildStreamName };

// All possible streams from all devices
export const allStreams = derived(devices, ($devices) => {
  const streams: CameraStream[] = [];
  for (const device of $devices) {
    for (const channel of device.channels) {
      if (!channel.enabled) continue;
      const streamName = buildStreamName(device, channel);
      streams.push({ device, channel, streamName });
    }
  }
  return streams;
});

// Only streams whose streamName is in selectedChannels
export const selectedStreams = derived(
  [allStreams, selectedChannels],
  ([$streams, $selected]) => $streams.filter((s) => $selected.has(s.streamName))
);

// Grid size = total tiles for the current layout
export const gridSize = derived(gridLayout, ($layout) => $layout);

// Paged slice of selected streams
export const pagedStreams = derived(
  [selectedStreams, gridSize, currentPage],
  ([$streams, $size, $page]) => {
    const start = $page * $size;
    return $streams.slice(start, start + $size);
  }
);

export const totalPages = derived(
  [selectedStreams, gridSize],
  ([$streams, $size]) => Math.max(1, Math.ceil($streams.length / $size))
);
```

- [ ] **Step 3: Run type check**

Run: `npm run check`
Expected: 0 errors (there will be warnings from LiveView since it still references old types — that's fine, we fix it in Task 3).

Actually, LiveView references `$gridLayout.split("x")` which will break. The type check will show errors in `LiveView.svelte`. That's expected — we'll fix it in Task 3.

- [ ] **Step 4: Commit**

```bash
git add src/lib/types.ts src/lib/stores.ts
git commit -m "refactor: update stores for device tree — numeric grid sizes, selectedChannels, expandedDevices"
```

---

### Task 2: Create DeviceTree component

**Files:**
- Create: `src/lib/DeviceTree.svelte`

- [ ] **Step 1: Create `src/lib/DeviceTree.svelte`**

```svelte
<script lang="ts">
  import { createEventDispatcher, onMount, onDestroy } from "svelte";
  import { devices, selectedChannels, expandedDevices } from "./stores";
  import { updateDevice, snapshot } from "./api";
  import { buildStreamName } from "./stores";
  import type { Device, Channel, CameraStream } from "./types";

  const dispatch = createEventDispatcher<{ fullscreen: CameraStream }>();

  // Thumbnail cache: streamName -> blob URL
  let thumbnails: Record<string, string> = {};
  let thumbnailErrors: Set<string> = new Set();
  let refreshInterval: ReturnType<typeof setInterval>;

  // Inline rename state
  let renamingDevice: string | null = null;   // device id
  let renamingChannel: string | null = null;  // "deviceId:channelNumber"
  let renameValue = "";

  // --- Expand / Collapse ---

  function toggleExpand(deviceId: string) {
    expandedDevices.update((s) => {
      const next = new Set(s);
      if (next.has(deviceId)) next.delete(deviceId);
      else next.add(deviceId);
      return next;
    });
  }

  // --- Channel Selection ---

  function toggleChannel(device: Device, channel: Channel) {
    const name = buildStreamName(device, channel);
    selectedChannels.update((s) => {
      const next = new Set(s);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  }

  function isChannelSelected(device: Device, channel: Channel, $sel: Set<string>): boolean {
    return $sel.has(buildStreamName(device, channel));
  }

  function toggleAllChannels(device: Device) {
    const enabled = device.channels.filter((c) => c.enabled);
    const names = enabled.map((c) => buildStreamName(device, c));
    selectedChannels.update((s) => {
      const next = new Set(s);
      const allSelected = names.every((n) => next.has(n));
      if (allSelected) {
        names.forEach((n) => next.delete(n));
      } else {
        names.forEach((n) => next.add(n));
      }
      return next;
    });
  }

  function deviceCheckState(device: Device, $sel: Set<string>): "all" | "some" | "none" {
    const enabled = device.channels.filter((c) => c.enabled);
    if (enabled.length === 0) return "none";
    const names = enabled.map((c) => buildStreamName(device, c));
    const count = names.filter((n) => $sel.has(n)).length;
    if (count === 0) return "none";
    if (count === names.length) return "all";
    return "some";
  }

  // --- Thumbnails ---

  async function fetchThumbnail(device: Device, channel: Channel) {
    const name = buildStreamName(device, channel);
    try {
      const bytes: number[] = await snapshot(device.id, channel.number);
      const blob = new Blob([new Uint8Array(bytes)], { type: "image/jpeg" });
      const url = URL.createObjectURL(blob);
      // Revoke old URL if exists
      if (thumbnails[name]) URL.revokeObjectURL(thumbnails[name]);
      thumbnails[name] = url;
      thumbnails = thumbnails; // trigger reactivity
      thumbnailErrors.delete(name);
      thumbnailErrors = thumbnailErrors;
    } catch {
      thumbnailErrors.add(name);
      thumbnailErrors = thumbnailErrors;
    }
  }

  function refreshAllThumbnails() {
    for (const device of $devices) {
      if (!$expandedDevices.has(device.id)) continue;
      for (const channel of device.channels) {
        if (!channel.enabled) continue;
        fetchThumbnail(device, channel);
      }
    }
  }

  onMount(() => {
    refreshAllThumbnails();
    refreshInterval = setInterval(refreshAllThumbnails, 30000);
  });

  onDestroy(() => {
    clearInterval(refreshInterval);
    // Revoke all blob URLs
    for (const url of Object.values(thumbnails)) {
      URL.revokeObjectURL(url);
    }
  });

  // Fetch thumbnails when a device is expanded
  $: {
    for (const device of $devices) {
      if ($expandedDevices.has(device.id)) {
        for (const channel of device.channels) {
          if (!channel.enabled) continue;
          const name = buildStreamName(device, channel);
          if (!thumbnails[name] && !thumbnailErrors.has(name)) {
            fetchThumbnail(device, channel);
          }
        }
      }
    }
  }

  // --- Rename ---

  function startRenameDevice(device: Device) {
    renamingDevice = device.id;
    renamingChannel = null;
    renameValue = device.name;
  }

  function startRenameChannel(device: Device, channel: Channel) {
    renamingChannel = `${device.id}:${channel.number}`;
    renamingDevice = null;
    renameValue = channel.name;
  }

  async function confirmRename() {
    if (renamingDevice) {
      const device = $devices.find((d) => d.id === renamingDevice);
      if (device && renameValue.trim() && renameValue !== device.name) {
        try {
          await updateDevice(device.id, { name: renameValue.trim() });
          devices.update((devs) =>
            devs.map((d) => (d.id === device.id ? { ...d, name: renameValue.trim() } : d))
          );
        } catch (e) {
          console.error("Rename device failed:", e);
        }
      }
      renamingDevice = null;
    } else if (renamingChannel) {
      const [devId, chNumStr] = renamingChannel.split(":");
      const chNum = parseInt(chNumStr);
      const device = $devices.find((d) => d.id === devId);
      if (device) {
        const newChannels = device.channels.map((c) =>
          c.number === chNum ? { ...c, name: renameValue.trim() } : c
        );
        try {
          await updateDevice(device.id, { channels: newChannels });
          devices.update((devs) =>
            devs.map((d) => (d.id === devId ? { ...d, channels: newChannels } : d))
          );
        } catch (e) {
          console.error("Rename channel failed:", e);
        }
      }
      renamingChannel = null;
    }
  }

  function cancelRename() {
    renamingDevice = null;
    renamingChannel = null;
  }

  function handleRenameKeydown(e: KeyboardEvent) {
    if (e.key === "Enter") confirmRename();
    else if (e.key === "Escape") cancelRename();
  }

  // --- Fullscreen ---

  function openFullscreen(device: Device, channel: Channel) {
    const streamName = buildStreamName(device, channel);
    dispatch("fullscreen", { device, channel, streamName });
  }

  // --- Computed ---

  $: selectedCount = $selectedChannels.size;
</script>

<div class="device-tree">
  <div class="tree-header">
    <span class="tree-title">Devices</span>
  </div>

  <div class="tree-body">
    {#each $devices as device (device.id)}
      {@const expanded = $expandedDevices.has(device.id)}
      {@const checkState = deviceCheckState(device, $selectedChannels)}
      <div class="device-group">
        <!-- Device row -->
        <div class="device-row">
          <input
            type="checkbox"
            checked={checkState === "all"}
            indeterminate={checkState === "some"}
            on:change={() => toggleAllChannels(device)}
            on:click|stopPropagation
            class="device-checkbox"
          />

          <!-- svelte-ignore a11y-no-static-element-interactions -->
          <div class="device-name" on:click={() => toggleExpand(device.id)} on:keydown={() => {}}>
            <span class="expand-icon">{expanded ? "\u25BC" : "\u25B6"}</span>
            {#if renamingDevice === device.id}
              <!-- svelte-ignore a11y-autofocus -->
              <input
                type="text"
                class="rename-input"
                bind:value={renameValue}
                on:keydown={handleRenameKeydown}
                on:blur={confirmRename}
                on:click|stopPropagation
                autofocus
              />
            {:else}
              <span class="name-text">{device.name}</span>
            {/if}
          </div>

          <button
            class="icon-btn"
            title="Rename device"
            on:click|stopPropagation={() => startRenameDevice(device)}
          >&#x270E;</button>
        </div>

        <!-- Channel list -->
        {#if expanded}
          <div class="channel-list">
            {#each device.channels as channel (channel.number)}
              {#if channel.enabled}
                {@const streamName = buildStreamName(device, channel)}
                {@const selected = $selectedChannels.has(streamName)}
                <div class="channel-row" class:selected>
                  <input
                    type="checkbox"
                    checked={selected}
                    on:change={() => toggleChannel(device, channel)}
                    on:click|stopPropagation
                    class="channel-checkbox"
                  />

                  <!-- svelte-ignore a11y-no-static-element-interactions -->
                  <!-- svelte-ignore a11y-click-events-have-key-events -->
                  <div
                    class="channel-thumb"
                    on:click={() => openFullscreen(device, channel)}
                  >
                    {#if thumbnails[streamName]}
                      <img src={thumbnails[streamName]} alt="CH{channel.number}" />
                    {:else if thumbnailErrors.has(streamName)}
                      <div class="thumb-error">&#x1F4F7;</div>
                    {:else}
                      <div class="thumb-loading"></div>
                    {/if}
                  </div>

                  <!-- svelte-ignore a11y-no-static-element-interactions -->
                  <!-- svelte-ignore a11y-click-events-have-key-events -->
                  <div
                    class="channel-label"
                    on:click={() => openFullscreen(device, channel)}
                  >
                    {#if renamingChannel === `${device.id}:${channel.number}`}
                      <!-- svelte-ignore a11y-autofocus -->
                      <input
                        type="text"
                        class="rename-input"
                        bind:value={renameValue}
                        on:keydown={handleRenameKeydown}
                        on:blur={confirmRename}
                        on:click|stopPropagation
                        autofocus
                      />
                    {:else}
                      <span class="ch-number">CH{channel.number}</span>
                      {#if channel.name}
                        <span class="ch-name">{channel.name}</span>
                      {/if}
                    {/if}
                  </div>

                  <button
                    class="icon-btn"
                    title="Rename channel"
                    on:click|stopPropagation={() => startRenameChannel(device, channel)}
                  >&#x270E;</button>
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      </div>
    {/each}

    {#if $devices.length === 0}
      <div class="tree-empty">No devices configured.</div>
    {/if}
  </div>

  <div class="tree-footer">
    <span>{selectedCount} channel{selectedCount !== 1 ? "s" : ""} selected</span>
  </div>
</div>

<style>
  .device-tree {
    width: 250px;
    min-width: 250px;
    display: flex;
    flex-direction: column;
    background: var(--bg-secondary);
    border-right: 1px solid var(--border);
    height: 100%;
    overflow: hidden;
  }

  .tree-header {
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .tree-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .tree-body {
    flex: 1;
    overflow-y: auto;
    padding: 4px 0;
  }

  .tree-footer {
    padding: 8px 12px;
    border-top: 1px solid var(--border);
    font-size: 11px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .tree-empty {
    padding: 20px 12px;
    text-align: center;
    color: var(--text-muted);
    font-size: 12px;
  }

  /* Device row */
  .device-group {
    margin-bottom: 2px;
  }

  .device-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    cursor: pointer;
  }

  .device-row:hover {
    background: var(--bg-hover);
  }

  .device-checkbox {
    flex-shrink: 0;
    accent-color: var(--accent);
    cursor: pointer;
  }

  .device-name {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .expand-icon {
    font-size: 9px;
    color: var(--text-muted);
    flex-shrink: 0;
    width: 12px;
  }

  .name-text {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Channel row */
  .channel-list {
    padding-left: 12px;
  }

  .channel-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
  }

  .channel-row:hover {
    background: var(--bg-hover);
  }

  .channel-row.selected {
    background: rgba(79, 195, 247, 0.08);
  }

  .channel-checkbox {
    flex-shrink: 0;
    accent-color: var(--accent);
    cursor: pointer;
  }

  .channel-thumb {
    width: 48px;
    height: 36px;
    flex-shrink: 0;
    border-radius: 3px;
    overflow: hidden;
    background: var(--bg-primary);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .channel-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .thumb-error {
    font-size: 16px;
    color: var(--text-muted);
  }

  .thumb-loading {
    width: 100%;
    height: 100%;
    background: var(--bg-surface);
    animation: pulse 1.5s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 0.4; }
    50% { opacity: 0.8; }
  }

  .channel-label {
    flex: 1;
    min-width: 0;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .ch-number {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .ch-name {
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Icon button (pencil) */
  .icon-btn {
    background: transparent;
    padding: 2px 4px;
    font-size: 12px;
    color: var(--text-muted);
    opacity: 0;
    flex-shrink: 0;
  }

  .device-row:hover .icon-btn,
  .channel-row:hover .icon-btn {
    opacity: 1;
  }

  .icon-btn:hover {
    color: var(--accent);
    background: transparent;
  }

  /* Rename input */
  .rename-input {
    width: 100%;
    padding: 2px 6px;
    font-size: 12px;
    background: var(--bg-primary);
    border: 1px solid var(--accent);
    color: var(--text-primary);
    border-radius: 3px;
  }
</style>
```

- [ ] **Step 2: Verify the file was created**

Run: `ls -la src/lib/DeviceTree.svelte`
Expected: File exists.

- [ ] **Step 3: Commit**

```bash
git add src/lib/DeviceTree.svelte
git commit -m "feat: add DeviceTree component with checkboxes, thumbnails, and inline rename"
```

---

### Task 3: Rewrite LiveView with new layout

**Files:**
- Modify: `src/lib/LiveView.svelte` (full rewrite)

- [ ] **Step 1: Rewrite `src/lib/LiveView.svelte`**

Replace the full contents:

```svelte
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

  /* Grid area */
  .grid-area {
    flex: 1;
    display: flex;
    flex-direction: column;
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
```

- [ ] **Step 2: Run type check**

Run: `npm run check`
Expected: 0 errors. Warnings about a11y on the img element in WebRtcPlayer are fine.

- [ ] **Step 3: Commit**

```bash
git add src/lib/LiveView.svelte
git commit -m "feat: redesign LiveView with device tree sidebar and configurable grid"
```

---

### Task 4: Build and verify

**Files:** None (verification only)

- [ ] **Step 1: Run full type check**

Run: `npm run check`
Expected: `COMPLETED X FILES 0 ERRORS`

- [ ] **Step 2: Build Rust backend**

Run: `cd src-tauri && cargo check`
Expected: `Finished` with no errors (Rust code unchanged in this plan, but verify nothing broke).

- [ ] **Step 3: Commit any fixes if needed**

If any type errors surfaced, fix them and commit:

```bash
git add -A
git commit -m "fix: resolve type check errors from live view redesign"
```
