<script lang="ts">
  import { onMount } from "svelte";
  import { currentView, devices } from "$lib/stores";
  import { getDevices } from "$lib/api";
  import Sidebar from "$lib/Sidebar.svelte";
  import DeviceManager from "$lib/DeviceManager.svelte";
  import LiveView from "$lib/LiveView.svelte";
  import PlaybackView from "$lib/PlaybackView.svelte";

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
  <main class="content" class:no-padding={$currentView === "live" || $currentView === "playback"}>
    {#if $currentView === "live"}
      <LiveView />
    {:else if $currentView === "playback"}
      <PlaybackView />
    {:else if $currentView === "devices"}
      <DeviceManager />
    {/if}
  </main>
</div>

<style>
  .content { flex: 1; overflow: auto; padding: 16px; display: flex; flex-direction: column; }
  .content.no-padding { padding: 0; overflow: hidden; }
</style>
