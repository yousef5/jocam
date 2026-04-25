<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { Recording } from "./types";

  export let recordings: Recording[] = [];
  export let currentRecording: Recording | null = null;

  const dispatch = createEventDispatcher<{
    select: Recording;
    clip: { startSeconds: number; endSeconds: number };
  }>();

  const hours = Array.from({ length: 24 }, (_, i) => i);

  function toSecondsOfDay(dt: string): number {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  function toPct(seconds: number): number {
    return Math.min(100, Math.max(0, (seconds / 86400) * 100));
  }

  function formatTime(seconds: number): string {
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = Math.floor(seconds % 60);
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }

  function formatRecTime(dt: string): string {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return dt;
    return d.toLocaleTimeString("en-US", { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  // --- Clip range state ---
  let clipStartPct = -1;
  let clipEndPct = -1;
  let dragging: "start" | "end" | "new" | null = null;
  let trackEl: HTMLDivElement;

  $: hasClip = clipStartPct >= 0 && clipEndPct >= 0 && clipEndPct > clipStartPct;
  $: clipStartSeconds = (clipStartPct / 100) * 86400;
  $: clipEndSeconds = (clipEndPct / 100) * 86400;

  function pctFromEvent(e: MouseEvent): number {
    if (!trackEl) return 0;
    const rect = trackEl.getBoundingClientRect();
    return Math.min(100, Math.max(0, ((e.clientX - rect.left) / rect.width) * 100));
  }

  function handleTrackMouseDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const pct = pctFromEvent(e);
    // Start a new clip selection
    clipStartPct = pct;
    clipEndPct = pct;
    dragging = "new";
    e.preventDefault();
  }

  function handleMouseMove(e: MouseEvent) {
    if (!dragging) return;
    const pct = pctFromEvent(e);
    if (dragging === "new" || dragging === "end") {
      clipEndPct = Math.max(clipStartPct + 0.1, pct);
    } else if (dragging === "start") {
      clipStartPct = Math.min(clipEndPct - 0.1, pct);
    }
  }

  function handleMouseUp() {
    if (dragging) {
      dragging = null;
      if (hasClip) {
        dispatch("clip", { startSeconds: clipStartSeconds, endSeconds: clipEndSeconds });
      }
    }
  }

  function handleHandleMouseDown(e: MouseEvent, which: "start" | "end") {
    e.stopPropagation();
    e.preventDefault();
    dragging = which;
  }

  function clearClip() {
    clipStartPct = -1;
    clipEndPct = -1;
  }

  // Tooltip
  let hoveredRec: Recording | null = null;
  let tooltipX = 0;
  let tooltipY = 0;
</script>

<svelte:window on:mousemove={handleMouseMove} on:mouseup={handleMouseUp} />

<div class="timeline">
  <!-- Hour markers -->
  <div class="hour-markers">
    {#each hours as h}
      {#if h % 3 === 0}
        <div class="hour-label" style="left: {toPct(h * 3600)}%">
          {String(h).padStart(2, "0")}
        </div>
      {/if}
    {/each}
  </div>

  <!-- Bar track -->
  <!-- svelte-ignore a11y-no-static-element-interactions -->
  <div
    class="bar-track"
    bind:this={trackEl}
    on:mousedown={handleTrackMouseDown}
  >
    <!-- Tick lines -->
    {#each hours as h}
      <div class="tick" style="left: {toPct(h * 3600)}%"></div>
    {/each}

    <!-- Recording segments -->
    {#each recordings as rec (rec.file_path)}
      {@const startPct = toPct(toSecondsOfDay(rec.start_time))}
      {@const endPct = toPct(toSecondsOfDay(rec.end_time))}
      {@const widthPct = Math.max(0.3, endPct - startPct)}
      <button
        class="segment"
        class:active={currentRecording === rec}
        style="left: {startPct}%; width: {widthPct}%;"
        on:click|stopPropagation={() => dispatch("select", rec)}
        on:mouseenter={() => { hoveredRec = rec; }}
        on:mouseleave={() => { hoveredRec = null; }}
        on:mousemove={(e) => { tooltipX = e.clientX; tooltipY = e.clientY; }}
        aria-label="Recording {formatRecTime(rec.start_time)} to {formatRecTime(rec.end_time)}"
      ></button>
    {/each}

    <!-- Clip range overlay -->
    {#if hasClip}
      <div
        class="clip-overlay"
        style="left: {clipStartPct}%; width: {clipEndPct - clipStartPct}%;"
      ></div>
      <!-- svelte-ignore a11y-no-static-element-interactions -->
      <div
        class="clip-handle clip-handle-start"
        style="left: {clipStartPct}%;"
        on:mousedown={(e) => handleHandleMouseDown(e, "start")}
      ></div>
      <!-- svelte-ignore a11y-no-static-element-interactions -->
      <div
        class="clip-handle clip-handle-end"
        style="left: {clipEndPct}%;"
        on:mousedown={(e) => handleHandleMouseDown(e, "end")}
      ></div>
    {/if}
  </div>

  <!-- Clip info row -->
  <div class="clip-info">
    {#if hasClip}
      <span class="clip-range">{formatTime(clipStartSeconds)} — {formatTime(clipEndSeconds)}</span>
      <button class="clip-clear" on:click={clearClip}>Clear</button>
    {:else}
      <span class="clip-hint">Drag on timeline to select clip range</span>
    {/if}
  </div>

  <!-- Tooltip -->
  {#if hoveredRec}
    <div class="tooltip" style="left: {tooltipX}px; top: {tooltipY - 52}px;">
      <span class="tip-time">{formatRecTime(hoveredRec.start_time)}</span>
      <span class="tip-sep">–</span>
      <span class="tip-time">{formatRecTime(hoveredRec.end_time)}</span>
    </div>
  {/if}

  {#if recordings.length === 0}
    <div class="no-recs">No recordings found</div>
  {/if}
</div>

<style>
  .timeline {
    position: relative;
    width: 100%;
    user-select: none;
    padding: 4px 0 0;
  }

  .hour-markers {
    position: relative;
    height: 16px;
    margin-bottom: 2px;
  }

  .hour-label {
    position: absolute;
    transform: translateX(-50%);
    font-size: 9px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .hour-label:first-child { transform: translateX(0); }

  .bar-track {
    position: relative;
    height: 32px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow: visible;
    cursor: crosshair;
  }

  .tick {
    position: absolute;
    top: 0;
    width: 1px;
    height: 100%;
    background: rgba(255, 255, 255, 0.04);
    pointer-events: none;
  }

  .segment {
    position: absolute;
    top: 3px;
    height: calc(100% - 6px);
    background: var(--accent);
    opacity: 0.65;
    border-radius: 2px;
    border: none;
    padding: 0;
    cursor: pointer;
    transition: opacity 0.1s;
    min-width: 3px;
    z-index: 1;
  }

  .segment:hover, .segment.active {
    opacity: 1;
  }

  /* Clip overlay */
  .clip-overlay {
    position: absolute;
    top: 0;
    height: 100%;
    background: rgba(255, 167, 38, 0.25);
    border-top: 2px solid var(--warning);
    border-bottom: 2px solid var(--warning);
    pointer-events: none;
    z-index: 2;
  }

  .clip-handle {
    position: absolute;
    top: -2px;
    width: 8px;
    height: calc(100% + 4px);
    background: var(--warning);
    border-radius: 2px;
    cursor: ew-resize;
    z-index: 3;
    transform: translateX(-50%);
  }

  .clip-handle:hover {
    background: #ffb74d;
  }

  /* Clip info */
  .clip-info {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0 2px;
    min-height: 22px;
  }

  .clip-range {
    font-size: 11px;
    color: var(--warning);
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
  }

  .clip-hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  .clip-clear {
    padding: 2px 8px;
    font-size: 10px;
    background: transparent;
    color: var(--text-muted);
    border: 1px solid var(--border);
  }

  .clip-clear:hover {
    color: var(--text-primary);
    border-color: var(--text-muted);
  }

  /* Tooltip */
  .tooltip {
    position: fixed;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-size: 11px;
    color: var(--text-primary);
    white-space: nowrap;
    pointer-events: none;
    z-index: 9999;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
    display: flex;
    gap: 4px;
  }

  .tip-time {
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
  }

  .tip-sep { color: var(--text-muted); }

  .no-recs {
    text-align: center;
    font-size: 11px;
    color: var(--text-muted);
    padding: 4px 0;
  }
</style>
