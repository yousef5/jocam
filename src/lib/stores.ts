import { writable, derived } from "svelte/store";
import type { Device, View, GridLayout, CameraStream } from "./types";

export const devices = writable<Device[]>([]);
export const currentView = writable<View>("live");
export const gridLayout = writable<GridLayout>("3x3");
export const currentPage = writable(0);
export const selectedDeviceFilter = writable<string | null>(null);

export const allStreams = derived([devices, selectedDeviceFilter], ([$devices, $filter]) => {
  const streams: CameraStream[] = [];
  for (const device of $devices) {
    if ($filter && device.id !== $filter) continue;
    for (const channel of device.channels) {
      if (!channel.enabled) continue;
      const streamName = `${device.name.toLowerCase().replace(/ /g, "_").replace(/[()+ ]/g, "")}_ch${channel.number}`;
      streams.push({ device, channel, streamName });
    }
  }
  return streams;
});

export const gridSize = derived(gridLayout, ($layout) => {
  const cols = parseInt($layout.split("x")[0]);
  return cols * cols;
});

export const pagedStreams = derived([allStreams, gridSize, currentPage], ([$streams, $size, $page]) => {
  const start = $page * $size;
  return $streams.slice(start, start + $size);
});

export const totalPages = derived([allStreams, gridSize], ([$streams, $size]) =>
  Math.max(1, Math.ceil($streams.length / $size))
);
