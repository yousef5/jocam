<script lang="ts">
  import { currentView } from "$lib/stores";
  import Sidebar from "$lib/Sidebar.svelte";
  import DeviceManager from "$lib/DeviceManager.svelte";
</script>

<div id="app">
  <Sidebar />
  <main class="content">
    {#if $currentView === "live"}
      <div class="placeholder"><h2>Live View</h2><p>Camera grid coming soon...</p></div>
    {:else if $currentView === "playback"}
      <div class="placeholder"><h2>Playback</h2><p>Recording playback coming soon...</p></div>
    {:else if $currentView === "devices"}
      <DeviceManager />
    {/if}
  </main>
</div>

<style>
  .content { flex: 1; overflow: auto; padding: 16px; display: flex; flex-direction: column; }
  .placeholder { display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100%; color: var(--text-muted); }
</style>
