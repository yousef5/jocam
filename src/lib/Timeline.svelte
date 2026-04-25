<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { Recording } from "./types";

  export let recordings: Recording[] = [];

  const dispatch = createEventDispatcher<{ select: Recording }>();

  // Convert an ISO/datetime string to seconds since midnight
  function toSecondsOfDay(dt: string): number {
    // dt may look like "2024-01-15 14:32:00" or ISO "2024-01-15T14:32:00"
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return 0;
    return d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  }

  function toPct(seconds: number): number {
    return Math.min(100, Math.max(0, (seconds / 86400) * 100));
  }

  const hours = Array.from({ length: 24 }, (_, i) => i);

  function formatTime(dt: string): string {
    const normalized = dt.replace(" ", "T");
    const d = new Date(normalized);
    if (isNaN(d.getTime())) return dt;
    return d.toLocaleTimeString("en-US", { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  let hoveredRec: Recording | null = null;
  let tooltipX = 0;
  let tooltipY = 0;

  function handleSegmentMouseMove(e: MouseEvent) {
    tooltipX = e.clientX;
    tooltipY = e.clientY;
  }
</script>

<div class="timeline">
  <!-- Hour markers -->
  <div class="hour-markers">
    {#each hours as h}
      <div class="hour-label" style="left: {toPct(h * 3600)}%">
        {String(h).padStart(2, "0")}
      </div>
    {/each}
  </div>

  <!-- Recording bar -->
  <div class="bar-track">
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
        style="left: {startPct}%; width: {widthPct}%;"
        title="{formatTime(rec.start_time)} – {formatTime(rec.end_time)}"
        on:click={() => dispatch("select", rec)}
        on:mouseenter={() => { hoveredRec = rec; }}
        on:mouseleave={() => { hoveredRec = null; }}
        on:mousemove={handleSegmentMouseMove}
        aria-label="Recording from {formatTime(rec.start_time)} to {formatTime(rec.end_time)}"
      ></button>
    {/each}
  </div>

  <!-- Tooltip -->
  {#if hoveredRec}
    <div
      class="tooltip"
      style="left: {tooltipX}px; top: {tooltipY - 52}px;"
    >
      <span class="tip-time">{formatTime(hoveredRec.start_time)}</span>
      <span class="tip-sep">–</span>
      <span class="tip-time">{formatTime(hoveredRec.end_time)}</span>
    </div>
  {/if}

  {#if recordings.length === 0}
    <div class="no-recs">No recordings found for this period</div>
  {/if}
</div>

<style>
  .timeline {
    position: relative;
    width: 100%;
    user-select: none;
    padding: 4px 0 8px;
  }

  /* Hour markers row */
  .hour-markers {
    position: relative;
    height: 18px;
    margin-bottom: 2px;
  }

  .hour-label {
    position: absolute;
    transform: translateX(-50%);
    font-size: 10px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  /* First and last labels don't overflow */
  .hour-label:first-child { transform: translateX(0); }

  /* Recording bar */
  .bar-track {
    position: relative;
    height: 28px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  /* Tick marks */
  .tick {
    position: absolute;
    top: 0;
    width: 1px;
    height: 100%;
    background: rgba(255, 255, 255, 0.04);
    pointer-events: none;
  }

  /* Recording segment */
  .segment {
    position: absolute;
    top: 3px;
    height: calc(100% - 6px);
    background: var(--accent);
    opacity: 0.75;
    border-radius: 2px;
    border: none;
    padding: 0;
    cursor: pointer;
    transition: opacity 0.1s, top 0.1s, height 0.1s;
    min-width: 3px;
  }

  .segment:hover {
    opacity: 1;
    top: 1px;
    height: calc(100% - 2px);
  }

  /* Tooltip - fixed position */
  .tooltip {
    position: fixed;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 5px 10px;
    font-size: 12px;
    color: var(--text-primary);
    white-space: nowrap;
    pointer-events: none;
    z-index: 9999;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tip-time {
    font-variant-numeric: tabular-nums;
    font-family: "JetBrains Mono", monospace;
  }

  .tip-sep {
    color: var(--text-muted);
  }

  /* No recordings */
  .no-recs {
    position: absolute;
    inset: 20px 0 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--text-muted);
    pointer-events: none;
  }
</style>
