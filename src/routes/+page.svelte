<script lang="ts">
  import { onMount } from "svelte";
  import { currentView, devices } from "$lib/stores";
  import { getDevices } from "$lib/api";
  import Sidebar from "$lib/Sidebar.svelte";

  onMount(async () => {
    try {
      $devices = await getDevices();
    } catch (e) {
      console.error("Failed to load devices:", e);
    }
  });
</script>

<div id="app">
  <Sidebar />
  <main class="content">
    {#if $currentView === "live"}
      <div class="placeholder"><h2>Live View</h2><p>Camera grid coming soon...</p></div>
    {:else if $currentView === "playback"}
      <div class="placeholder"><h2>Playback</h2><p>Recording playback coming soon...</p></div>
    {:else if $currentView === "devices"}
      <div class="placeholder"><h2>Devices</h2><p>Device management coming soon...</p></div>
    {/if}
  </main>
</div>

<style>
  .content { flex: 1; overflow: auto; padding: 16px; }
  .placeholder { display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100%; color: var(--text-muted); }
</style>
