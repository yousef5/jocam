<script lang="ts">
  import { ptzControl, ptzStop } from "./api";

  export let deviceId: string;
  export let channel: number;

  let speed = 4;

  // Map button → PTZ action string (as expected by backend)
  const buttons: { label: string; action: string; col: number; row: number }[] = [
    { label: "↖", action: "LeftUp",    col: 1, row: 1 },
    { label: "↑", action: "Up",        col: 2, row: 1 },
    { label: "↗", action: "RightUp",   col: 3, row: 1 },
    { label: "←", action: "Left",      col: 1, row: 2 },
    // center cell is empty
    { label: "→", action: "Right",     col: 3, row: 2 },
    { label: "↙", action: "LeftDown",  col: 1, row: 3 },
    { label: "↓", action: "Down",      col: 2, row: 3 },
    { label: "↘", action: "RightDown", col: 3, row: 3 },
  ];

  const extraButtons: { label: string; action: string }[] = [
    { label: "Z+", action: "ZoomTele" },
    { label: "Z−", action: "ZoomWide" },
    { label: "F+", action: "FocusFar" },
    { label: "F−", action: "FocusNear" },
    { label: "I+", action: "IrisOpen" },
    { label: "I−", action: "IrisClose" },
  ];

  async function startMove(action: string) {
    try { await ptzControl(deviceId, channel, action, speed); } catch {}
  }

  async function stopMove(action: string) {
    try { await ptzStop(deviceId, channel, action); } catch {}
  }
</script>

<div class="ptz">
  <!-- Directional pad -->
  <div class="dpad">
    {#each buttons as btn}
      <button
        class="dir-btn"
        style="grid-column: {btn.col}; grid-row: {btn.row};"
        on:mousedown={() => startMove(btn.action)}
        on:mouseup={() => stopMove(btn.action)}
        on:mouseleave={() => stopMove(btn.action)}
        title={btn.action}
      >
        {btn.label}
      </button>
    {/each}
    <!-- center indicator -->
    <div class="center-dot" style="grid-column:2; grid-row:2;">&#x25CF;</div>
  </div>

  <!-- Extra controls (Zoom, Focus, Iris) -->
  <div class="extra">
    {#each extraButtons as btn}
      <button
        class="extra-btn"
        on:mousedown={() => startMove(btn.action)}
        on:mouseup={() => stopMove(btn.action)}
        on:mouseleave={() => stopMove(btn.action)}
        title={btn.action}
      >
        {btn.label}
      </button>
    {/each}
  </div>

  <!-- Speed slider -->
  <div class="speed-row">
    <span class="speed-label">Speed</span>
    <input type="range" min="1" max="8" step="1" bind:value={speed} class="speed-slider" />
    <span class="speed-val">{speed}</span>
  </div>
</div>

<style>
  .ptz {
    position: absolute;
    bottom: 16px;
    right: 16px;
    background: rgba(0, 0, 0, 0.72);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    backdrop-filter: blur(4px);
    z-index: 20;
    user-select: none;
  }

  /* 3×3 directional grid */
  .dpad {
    display: grid;
    grid-template-columns: repeat(3, 36px);
    grid-template-rows: repeat(3, 36px);
    gap: 4px;
  }

  .dir-btn {
    width: 36px;
    height: 36px;
    padding: 0;
    font-size: 16px;
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background 0.1s;
  }

  .dir-btn:hover,
  .dir-btn:active {
    background: var(--accent);
    color: #111;
  }

  .center-dot {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    font-size: 10px;
  }

  /* Zoom / Focus / Iris: 3 pairs in a 3×2 grid */
  .extra {
    display: grid;
    grid-template-columns: repeat(3, 36px);
    grid-template-rows: repeat(2, 30px);
    gap: 4px;
  }

  .extra-btn {
    width: 36px;
    height: 30px;
    padding: 0;
    font-size: 11px;
    font-weight: 700;
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
  }

  .extra-btn:hover,
  .extra-btn:active {
    background: var(--accent);
    color: #111;
  }

  /* Speed row */
  .speed-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .speed-label {
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .speed-slider {
    flex: 1;
    accent-color: var(--accent);
    height: 4px;
    cursor: pointer;
    background: transparent;
    border: none;
    padding: 0;
  }

  .speed-val {
    font-size: 11px;
    color: var(--text-primary);
    min-width: 12px;
    text-align: right;
  }
</style>
