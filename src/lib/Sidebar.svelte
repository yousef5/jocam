<script lang="ts">
  import { currentView } from "./stores";
  import type { View } from "./types";

  const navItems: { view: View; icon: string; label: string }[] = [
    { view: "live", icon: "&#x25A3;", label: "Live View" },
    { view: "playback", icon: "&#x25B6;", label: "Playback" },
    { view: "devices", icon: "&#x2699;", label: "Devices" },
  ];

  function navigate(view: View) {
    $currentView = view;
  }
</script>

<nav class="sidebar">
  <div class="logo">JC</div>
  {#each navItems as item}
    <button class="nav-item" class:active={$currentView === item.view} on:click={() => navigate(item.view)} title={item.label}>
      <span class="icon">{@html item.icon}</span>
      <span class="label">{item.label}</span>
    </button>
  {/each}
</nav>

<style>
  .sidebar { width: var(--sidebar-width); background: var(--bg-secondary); display: flex; flex-direction: column; align-items: center; padding: 12px 0; gap: 4px; border-right: 1px solid var(--border); transition: width 0.2s; overflow: hidden; flex-shrink: 0; }
  .sidebar:hover { width: var(--sidebar-expanded); }
  .logo { font-size: 20px; font-weight: 800; color: var(--accent); margin-bottom: 20px; padding: 8px; letter-spacing: 1px; }
  .nav-item { width: calc(100% - 12px); display: flex; align-items: center; gap: 12px; padding: 12px; margin: 0 6px; border-radius: var(--radius); background: transparent; color: var(--text-secondary); font-size: 14px; transition: all 0.15s; white-space: nowrap; }
  .nav-item:hover { background: var(--bg-hover); color: var(--text-primary); }
  .nav-item.active { background: var(--bg-surface); color: var(--accent); }
  .icon { font-size: 18px; min-width: 24px; text-align: center; }
  .label { opacity: 0; transition: opacity 0.15s; }
  .sidebar:hover .label { opacity: 1; }
</style>
