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
