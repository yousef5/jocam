<script lang="ts">
  import { createEventDispatcher, onDestroy } from "svelte";
  import { devices, selectedChannels, expandedDevices, buildStreamName } from "./stores";
  import { updateDevice, snapshot } from "./api";
  import type { Device, Channel, CameraStream } from "./types";

  const dispatch = createEventDispatcher<{ fullscreen: CameraStream }>();

  // Inline rename state
  let renamingDeviceId: string | null = null;
  let renamingChannelKey: string | null = null; // "deviceId:channelNumber"
  let renameValue = "";

  // Thumbnail state: maps "deviceId:channelNumber" -> blob URL
  let thumbnails: Record<string, string> = {};
  let thumbnailErrors: Set<string> = new Set();
  let thumbnailLoading: Set<string> = new Set();

  // Refresh thumbnails every 30s
  let refreshTimer: ReturnType<typeof setInterval>;

  function channelKey(deviceId: string, ch: number): string {
    return `${deviceId}:${ch}`;
  }

  async function loadThumbnail(deviceId: string, channel: number) {
    const key = channelKey(deviceId, channel);
    thumbnailLoading.add(key);
    thumbnailLoading = thumbnailLoading;
    try {
      const bytes = await snapshot(deviceId, channel);
      const blob = new Blob([new Uint8Array(bytes)], { type: "image/jpeg" });
      const url = URL.createObjectURL(blob);
      // Revoke old URL if present
      if (thumbnails[key]) {
        URL.revokeObjectURL(thumbnails[key]);
      }
      thumbnails[key] = url;
      thumbnails = thumbnails;
      thumbnailErrors.delete(key);
      thumbnailErrors = thumbnailErrors;
    } catch {
      thumbnailErrors.add(key);
      thumbnailErrors = thumbnailErrors;
    } finally {
      thumbnailLoading.delete(key);
      thumbnailLoading = thumbnailLoading;
    }
  }

  function refreshAllThumbnails() {
    for (const device of $devices) {
      if (!$expandedDevices.has(device.id)) continue;
      for (const ch of device.channels) {
        if (!ch.enabled) continue;
        loadThumbnail(device.id, ch.number);
      }
    }
  }

  // Load thumbnails when a device is expanded
  $: {
    for (const device of $devices) {
      if ($expandedDevices.has(device.id)) {
        for (const ch of device.channels) {
          if (!ch.enabled) continue;
          const key = channelKey(device.id, ch.number);
          if (!thumbnails[key] && !thumbnailLoading.has(key)) {
            loadThumbnail(device.id, ch.number);
          }
        }
      }
    }
  }

  // Set up periodic refresh
  refreshTimer = setInterval(refreshAllThumbnails, 30000);
  onDestroy(() => {
    clearInterval(refreshTimer);
    // Revoke all blob URLs
    for (const url of Object.values(thumbnails)) {
      URL.revokeObjectURL(url);
    }
  });

  // --- Selection logic ---

  function getEnabledChannels(device: Device): Channel[] {
    return device.channels.filter((ch) => ch.enabled);
  }

  function getDeviceSelectionState(device: Device): "none" | "some" | "all" {
    const enabled = getEnabledChannels(device);
    if (enabled.length === 0) return "none";
    const selectedCount = enabled.filter((ch) =>
      $selectedChannels.has(buildStreamName(device, ch))
    ).length;
    if (selectedCount === 0) return "none";
    if (selectedCount === enabled.length) return "all";
    return "some";
  }

  function toggleDevice(device: Device) {
    const enabled = getEnabledChannels(device);
    const state = getDeviceSelectionState(device);
    selectedChannels.update((set) => {
      const next = new Set(set);
      if (state === "all") {
        // Deselect all
        for (const ch of enabled) {
          next.delete(buildStreamName(device, ch));
        }
      } else {
        // Select all
        for (const ch of enabled) {
          next.add(buildStreamName(device, ch));
        }
      }
      return next;
    });
  }

  function toggleChannel(device: Device, channel: Channel) {
    const streamName = buildStreamName(device, channel);
    selectedChannels.update((set) => {
      const next = new Set(set);
      if (next.has(streamName)) {
        next.delete(streamName);
      } else {
        next.add(streamName);
      }
      return next;
    });
  }

  function isChannelSelected(device: Device, channel: Channel): boolean {
    return $selectedChannels.has(buildStreamName(device, channel));
  }

  // --- Expand/collapse ---

  function toggleExpand(deviceId: string) {
    expandedDevices.update((set) => {
      const next = new Set(set);
      if (next.has(deviceId)) {
        next.delete(deviceId);
      } else {
        next.add(deviceId);
      }
      return next;
    });
  }

  // --- Inline rename ---

  function startDeviceRename(device: Device) {
    renamingDeviceId = device.id;
    renamingChannelKey = null;
    renameValue = device.name;
  }

  function startChannelRename(device: Device, channel: Channel) {
    renamingDeviceId = null;
    renamingChannelKey = channelKey(device.id, channel.number);
    renameValue = channel.name;
  }

  function cancelRename() {
    renamingDeviceId = null;
    renamingChannelKey = null;
    renameValue = "";
  }

  async function confirmDeviceRename(device: Device) {
    const newName = renameValue.trim();
    if (newName && newName !== device.name) {
      try {
        const updated = await updateDevice(device.id, { name: newName });
        // Update selectedChannels: old stream names → new stream names
        const enabled = getEnabledChannels(device);
        selectedChannels.update((set) => {
          const next = new Set(set);
          for (const ch of enabled) {
            const oldName = buildStreamName(device, ch);
            if (next.has(oldName)) {
              next.delete(oldName);
              next.add(buildStreamName({ ...device, name: newName } as Device, ch));
            }
          }
          return next;
        });
        devices.update((devs) =>
          devs.map((d) => (d.id === device.id ? updated : d))
        );
      } catch (e) {
        console.error("Failed to rename device:", e);
      }
    }
    cancelRename();
  }

  async function confirmChannelRename(device: Device, channel: Channel) {
    const newName = renameValue.trim();
    if (newName !== channel.name) {
      const updatedChannels = device.channels.map((ch) =>
        ch.number === channel.number ? { ...ch, name: newName } : ch
      );
      try {
        const updated = await updateDevice(device.id, { channels: updatedChannels });
        devices.update((devs) =>
          devs.map((d) => (d.id === device.id ? updated : d))
        );
      } catch (e) {
        console.error("Failed to rename channel:", e);
      }
    }
    cancelRename();
  }

  function handleRenameKeydown(e: KeyboardEvent, device: Device, channel?: Channel) {
    if (e.key === "Enter") {
      if (channel) {
        confirmChannelRename(device, channel);
      } else {
        confirmDeviceRename(device);
      }
    } else if (e.key === "Escape") {
      cancelRename();
    }
  }

  // --- Fullscreen ---

  function openFullscreen(device: Device, channel: Channel) {
    const streamName = buildStreamName(device, channel);
    dispatch("fullscreen", { device, channel, streamName });
  }

  // --- Svelte actions ---

  function autofocus(node: HTMLInputElement) {
    node.focus();
    node.select();
  }

  function indeterminate(node: HTMLInputElement, value: boolean) {
    node.indeterminate = value;
    return { update(v: boolean) { node.indeterminate = v; } };
  }

  // --- Selected count ---

  $: selectedCount = $selectedChannels.size;
</script>

<div class="device-tree">
  <div class="tree-header">Devices</div>

  <div class="tree-body">
    {#each $devices as device (device.id)}
      {@const selState = getDeviceSelectionState(device)}
      {@const isExpanded = $expandedDevices.has(device.id)}

      <!-- Device row -->
      <div class="device-row">
        <input
          type="checkbox"
          checked={selState === "all"}
          use:indeterminate={selState === "some"}
          on:change={() => toggleDevice(device)}
          class="device-checkbox"
        />

        {#if renamingDeviceId === device.id}
          <input
            type="text"
            class="rename-input"
            bind:value={renameValue}
            on:blur={() => confirmDeviceRename(device)}
            on:keydown={(e) => handleRenameKeydown(e, device)}
            use:autofocus
          />
        {:else}
          <span
            class="device-name"
            on:click={() => toggleExpand(device.id)}
            on:keydown={(e) => e.key === "Enter" && toggleExpand(device.id)}
            role="button"
            tabindex="0"
          >
            {device.name}
          </span>

          <button
            class="rename-btn"
            on:click|stopPropagation={() => startDeviceRename(device)}
            title="Rename device"
          >&#x270E;</button>

          <span
            class="expand-icon"
            on:click={() => toggleExpand(device.id)}
            on:keydown={(e) => e.key === "Enter" && toggleExpand(device.id)}
            role="button"
            tabindex="0"
          >
            {#if isExpanded}&#x25BC;{:else}&#x25B6;{/if}
          </span>
        {/if}
      </div>

      <!-- Channel rows -->
      {#if isExpanded}
        {#each getEnabledChannels(device) as channel (channel.number)}
          {@const key = channelKey(device.id, channel.number)}
          {@const isSelected = isChannelSelected(device, channel)}
          {@const thumbUrl = thumbnails[key]}
          {@const hasError = thumbnailErrors.has(key)}
          {@const isLoading = thumbnailLoading.has(key) && !thumbUrl}

          <div class="channel-row">
            <input
              type="checkbox"
              checked={isSelected}
              on:change={() => toggleChannel(device, channel)}
              class="channel-checkbox"
            />

            <!-- Thumbnail -->
            <!-- svelte-ignore a11y-click-events-have-key-events -->
            <div
              class="thumbnail"
              on:click={() => openFullscreen(device, channel)}
              role="button"
              tabindex="0"
              on:keydown={(e) => e.key === "Enter" && openFullscreen(device, channel)}
            >
              {#if thumbUrl}
                <img src={thumbUrl} alt="CH{channel.number}" />
              {:else if hasError}
                <span class="thumb-error">&#x1F4F7;</span>
              {:else if isLoading}
                <div class="thumb-loading"></div>
              {:else}
                <div class="thumb-loading"></div>
              {/if}
            </div>

            <!-- Channel label -->
            {#if renamingChannelKey === key}
              <input
                type="text"
                class="rename-input channel-rename-input"
                bind:value={renameValue}
                on:blur={() => confirmChannelRename(device, channel)}
                on:keydown={(e) => handleRenameKeydown(e, device, channel)}
                use:autofocus
              />
            {:else}
              <span
                class="channel-label"
                on:click={() => openFullscreen(device, channel)}
                on:keydown={(e) => e.key === "Enter" && openFullscreen(device, channel)}
                role="button"
                tabindex="0"
              >
                CH{channel.number}{#if channel.name}&nbsp;{channel.name}{/if}
              </span>

              <button
                class="rename-btn"
                on:click|stopPropagation={() => startChannelRename(device, channel)}
                title="Rename channel"
              >&#x270E;</button>
            {/if}
          </div>
        {/each}
      {/if}
    {/each}
  </div>

  <div class="tree-footer">
    {selectedCount} channel{selectedCount !== 1 ? "s" : ""} selected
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
    user-select: none;
  }

  .tree-header {
    padding: 12px 14px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .tree-body {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
  }

  .tree-footer {
    padding: 10px 14px;
    font-size: 12px;
    color: var(--text-muted);
    border-top: 1px solid var(--border);
    flex-shrink: 0;
  }

  /* Device row */
  .device-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    cursor: default;
    border-bottom: 1px solid var(--border);
  }

  .device-row:hover {
    background: var(--bg-hover);
  }

  .device-row:hover .rename-btn {
    opacity: 1;
  }

  .device-checkbox {
    flex-shrink: 0;
    accent-color: var(--accent);
    cursor: pointer;
    width: 15px;
    height: 15px;
  }

  .device-name {
    flex: 1;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .device-name:hover {
    color: var(--accent);
  }

  .expand-icon {
    flex-shrink: 0;
    font-size: 10px;
    color: var(--text-muted);
    cursor: pointer;
    padding: 2px 4px;
  }

  .expand-icon:hover {
    color: var(--text-primary);
  }

  /* Channel row */
  .channel-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px 5px 32px;
  }

  .channel-row:hover {
    background: var(--bg-hover);
  }

  .channel-row:hover .rename-btn {
    opacity: 1;
  }

  .channel-checkbox {
    flex-shrink: 0;
    accent-color: var(--accent);
    cursor: pointer;
    width: 14px;
    height: 14px;
  }

  /* Thumbnail */
  .thumbnail {
    width: 48px;
    height: 36px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--bg-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .thumbnail img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .thumb-error {
    font-size: 16px;
    color: var(--text-muted);
    line-height: 1;
  }

  .thumb-loading {
    width: 100%;
    height: 100%;
    background: linear-gradient(
      90deg,
      var(--bg-primary) 25%,
      var(--bg-surface) 50%,
      var(--bg-primary) 75%
    );
    background-size: 200% 100%;
    animation: pulse 1.5s ease-in-out infinite;
  }

  @keyframes pulse {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }

  /* Channel label */
  .channel-label {
    flex: 1;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .channel-label:hover {
    color: var(--accent);
  }

  /* Rename button (pencil) */
  .rename-btn {
    flex-shrink: 0;
    opacity: 0;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 13px;
    cursor: pointer;
    padding: 2px 4px;
    border-radius: var(--radius-sm);
    transition: opacity 0.15s, color 0.15s;
    line-height: 1;
  }

  .rename-btn:hover {
    color: var(--accent);
    background: none;
  }

  /* Rename input */
  .rename-input {
    flex: 1;
    min-width: 0;
    padding: 3px 6px;
    font-size: 13px;
    background: var(--bg-primary);
    border: 1px solid var(--accent);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    outline: none;
  }

  .channel-rename-input {
    font-size: 12px;
  }
</style>
