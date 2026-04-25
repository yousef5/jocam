# Live View Redesign — Design Spec

## Overview

Redesign the Live View from a flat camera grid with a device-filter dropdown to a sidebar-based device tree with channel selection, thumbnails, inline rename, and a configurable video grid.

## Layout

```
┌──────────┬───────────────────────┬──────────────────────┐
│ Nav 60px │  Device Tree ~250px   │     Video Grid       │
│          │                       │                      │
│  JC      │  ☑ Maktab        [✏]▼│  ┌──────┐ ┌──────┐  │
│          │   ☑ [img] CH1    [✏] │  │  V1  │ │  V2  │  │
│  ▣ Live  │   ☑ [img] CH2    [✏] │  └──────┘ └──────┘  │
│  ▶ Play  │   ☐ [img] CH3    [✏] │  ┌──────┐ ┌──────┐  │
│  ⚙ Dev   │                       │  │  V3  │ │  V4  │  │
│          │  ☐ Warehouse     [✏]► │  └──────┘ └──────┘  │
│          │                       │                      │
│          │───────────────────────│ Grid:[4] ◀ 1/3 ▶    │
│          │  12 channels selected │                      │
└──────────┴───────────────────────┴──────────────────────┘
```

Three columns left to right:

1. **Nav sidebar** (existing, 60px) — unchanged.
2. **Device tree panel** (new, ~250px fixed) — lists devices and channels with checkboxes, thumbnails, and rename controls.
3. **Video grid** (fills remaining width) — renders checked channels in an NxN grid with a toolbar and pagination.

## Device Tree Panel

### Device Row

Each device is a collapsible group:

- **Checkbox** — Selects or deselects all enabled channels for that device.
- **Device name** — Click to expand/collapse the channel list beneath it.
- **Pencil icon** — Triggers inline rename. Pressing Enter or blurring confirms; Escape cancels.
- **Collapse indicator** — `▼` when expanded, `►` when collapsed.

### Channel Row

Each channel under an expanded device:

- **Checkbox** — Toggles the channel into or out of the video grid.
- **Thumbnail** (~48 x 36 px) — A small snapshot of the channel. Fetched on mount via the existing `cmd_snapshot` Tauri command. Refreshed every 30 seconds while the tree is visible.
- **Channel label** — Shows `CH{number}` and the custom name if set (e.g., `CH1 Front Door`). Clicking the label opens the channel in the fullscreen viewer (existing `FullscreenView` component).
- **Pencil icon** — Inline rename for the channel. Works the same as device rename.

### Footer

A small status line at the bottom of the tree:

- `N channels selected` — count of currently checked channels.

## Video Grid

### Toolbar

Sits above the grid area:

- **Grid size selector** — Buttons or dropdown: `1 | 2 | 4 | 8 | 16 | 32`. Controls how many tiles are visible at once. Maps to grid layouts: 1x1, 1x2, 2x2, 2x4, 4x4, 4x8 (or nearest square/rectangular fit).
- **Pagination** — `◀ Page X / Y ▶` shown when selected channels exceed the grid size.

### Grid Rendering

- Only channels that are checked in the device tree appear in the grid.
- Tiles are rendered using the existing `CameraTile` component (which wraps `WebRtcPlayer`).
- **Only visible tiles start streams.** When paginating, streams for off-screen tiles are stopped to save resources.
- Empty cells (when selected count doesn't fill the last page) show a dashed-border placeholder.

### Grid Size Mapping

| Selector | Columns | Rows | Total Tiles |
|----------|---------|------|-------------|
| 1        | 1       | 1    | 1           |
| 2        | 2       | 1    | 2           |
| 4        | 2       | 2    | 4           |
| 8        | 4       | 2    | 8           |
| 16       | 4       | 4    | 16          |
| 32       | 8       | 4    | 32          |

## Interactions

| Action | Result |
|--------|--------|
| Check a channel checkbox | Channel added to grid (stream starts if visible) |
| Uncheck a channel checkbox | Channel removed from grid (stream stops) |
| Click channel label/thumbnail | Opens fullscreen viewer for that channel |
| Check device checkbox | All enabled channels selected |
| Uncheck device checkbox | All channels deselected |
| Click device name | Expand/collapse channel list |
| Click pencil icon (device) | Inline rename input for device name |
| Click pencil icon (channel) | Inline rename input for channel name |
| Change grid size | Grid re-renders with new layout; pagination recalculates |
| Click prev/next page | Grid shows next/previous page of selected channels |

## Rename

- Triggered by pencil icon click (or double-click on name).
- Name text is replaced with an `<input>` field pre-filled with current name.
- **Enter** or **blur** confirms the rename and calls `cmd_update_device` to persist.
- **Escape** cancels and restores the original name.
- Device rename updates `device.name`. Channel rename updates `channel.name` within the device.

## Thumbnails

- Fetched via the existing `cmd_snapshot(device_id, channel_number)` Tauri command, which returns JPEG bytes.
- Converted to a blob URL and displayed as an `<img>` in the channel row.
- Loaded on mount for all visible (expanded) device channels.
- Refreshed every 30 seconds via `setInterval`.
- Loading state: show a small gray placeholder until the snapshot arrives.
- Error state: show a camera-off icon if the snapshot fails.

## State Management

### New Stores

- `selectedChannels: writable<Set<string>>` — Set of selected stream names (e.g., `"maktab_ch1"`). Drives what appears in the grid.
- `expandedDevices: writable<Set<string>>` — Set of device IDs that are expanded in the tree.

### Modified Stores

- `gridLayout` — Change from `"2x2" | "3x3" | "4x4"` to a numeric type matching the selector values: `1 | 2 | 4 | 8 | 16 | 32`.
- `gridSize` derived store — Updated to use the new grid size mapping table above.
- `pagedStreams` derived store — Filters `allStreams` to only those whose `streamName` is in `selectedChannels`, then paginates.

### Removed

- `selectedDeviceFilter` store — No longer needed; device tree replaces the filter dropdown.

## Component Changes

### New Components

- **`DeviceTree.svelte`** — The full device tree panel. Loads devices, renders device groups with channel rows, manages expand/collapse, checkboxes, thumbnails, and rename.

### Modified Components

- **`LiveView.svelte`** — Remove the device filter dropdown and old toolbar. Add `DeviceTree` to the left. Keep the grid area on the right with the new grid size selector and pagination.

### Unchanged Components

- `CameraTile.svelte`, `WebRtcPlayer.svelte`, `FullscreenView.svelte`, `PtzControls.svelte` — No changes needed.

## File Changes Summary

| File | Action |
|------|--------|
| `src/lib/DeviceTree.svelte` | Create |
| `src/lib/LiveView.svelte` | Modify (new layout, remove old toolbar) |
| `src/lib/stores.ts` | Modify (new stores, update grid types) |
| `src/lib/types.ts` | Modify (update GridLayout type) |
