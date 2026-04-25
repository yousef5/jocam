<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { devices } from "./stores";
  import {
    getDevices,
    addDevice,
    updateDevice,
    deleteDevice,
    testConnection,
    detectChannels,
    importXml,
    getGo2RtcStatus,
    startGo2Rtc,
    restartGo2Rtc,
  } from "./api";
  import type { Device, NewDevice, Go2RtcStatus } from "./types";
  import DeviceForm from "./DeviceForm.svelte";

  // ─── State ───────────────────────────────────────────────────────────────────

  let loading = false;
  let go2rtcStatus: Go2RtcStatus | null = null;
  let go2rtcBusy = false;

  // Row-level status messages: deviceId → string
  let rowStatus: Record<string, { msg: string; ok: boolean }> = {};

  // Row-level busy flags
  let rowBusy: Record<string, boolean> = {};

  // DeviceForm modal
  let showForm = false;
  let formMode: "add" | "edit" = "add";
  let formInitial: Partial<NewDevice> = {};
  let editingDeviceId: string | null = null;

  // Import XML modal
  let showImportModal = false;
  let importPassword = "";
  let importBusy = false;
  let importError = "";

  // ─── Lifecycle ───────────────────────────────────────────────────────────────

  onMount(async () => {
    await refresh();
    await refreshGo2Rtc();
  });

  async function refresh() {
    loading = true;
    try {
      $devices = await getDevices();
    } catch (e) {
      console.error("Failed to load devices:", e);
    } finally {
      loading = false;
    }
  }

  async function refreshGo2Rtc() {
    try {
      go2rtcStatus = await getGo2RtcStatus();
    } catch {
      go2rtcStatus = null;
    }
  }

  // ─── go2rtc Controls ─────────────────────────────────────────────────────────

  async function handleStartGo2Rtc() {
    go2rtcBusy = true;
    try {
      await startGo2Rtc();
      await refreshGo2Rtc();
    } catch (e) {
      console.error("start go2rtc failed:", e);
    } finally {
      go2rtcBusy = false;
    }
  }

  async function handleRestartGo2Rtc() {
    go2rtcBusy = true;
    try {
      await restartGo2Rtc();
      await refreshGo2Rtc();
    } catch (e) {
      console.error("restart go2rtc failed:", e);
    } finally {
      go2rtcBusy = false;
    }
  }

  // ─── Device Form ─────────────────────────────────────────────────────────────

  function openAddForm() {
    formMode = "add";
    formInitial = {};
    editingDeviceId = null;
    showForm = true;
  }

  function openEditForm(device: Device) {
    formMode = "edit";
    formInitial = {
      name: device.name,
      ip: device.ip,
      port: device.port,
      username: device.username,
      password: device.password,
    };
    editingDeviceId = device.id;
    showForm = true;
  }

  async function handleFormSubmit(e: CustomEvent<NewDevice>) {
    const data = e.detail;
    showForm = false;
    try {
      if (formMode === "add") {
        const created = await addDevice(data);
        $devices = [...$devices, created];
      } else if (editingDeviceId) {
        const updated = await updateDevice(editingDeviceId, data);
        $devices = $devices.map((d) => (d.id === updated.id ? updated : d));
      }
    } catch (err) {
      console.error("Device save failed:", err);
    }
  }

  function handleFormCancel() {
    showForm = false;
  }

  // ─── Test Connection ──────────────────────────────────────────────────────────

  async function handleTest(device: Device) {
    if (rowBusy[device.id]) return;
    rowBusy[device.id] = true;
    rowStatus[device.id] = { msg: "Testing…", ok: true };
    try {
      const result = await testConnection(device.ip, device.port, device.username, device.password);
      if (result.success) {
        const ch = result.channel_count !== null ? ` (${result.channel_count} ch)` : "";
        rowStatus[device.id] = { msg: `OK${ch}`, ok: true };
      } else {
        rowStatus[device.id] = { msg: result.message || "Failed", ok: false };
      }
    } catch (e: any) {
      rowStatus[device.id] = { msg: String(e), ok: false };
    } finally {
      rowBusy[device.id] = false;
      rowStatus = rowStatus; // trigger reactivity
    }
  }

  // ─── Detect Channels ─────────────────────────────────────────────────────────

  async function handleDetect(device: Device) {
    if (rowBusy[device.id]) return;
    rowBusy[device.id] = true;
    rowStatus[device.id] = { msg: "Detecting…", ok: true };
    try {
      const channels = await detectChannels(device.id);
      $devices = $devices.map((d) =>
        d.id === device.id ? { ...d, channels } : d
      );
      rowStatus[device.id] = { msg: `${channels.length} ch found`, ok: true };
    } catch (e: any) {
      rowStatus[device.id] = { msg: String(e), ok: false };
    } finally {
      rowBusy[device.id] = false;
      rowStatus = rowStatus;
    }
  }

  // ─── Delete ───────────────────────────────────────────────────────────────────

  async function handleDelete(device: Device) {
    const confirmed = window.confirm(`Delete device "${device.name}"? This cannot be undone.`);
    if (!confirmed) return;
    try {
      await deleteDevice(device.id);
      $devices = $devices.filter((d) => d.id !== device.id);
      delete rowStatus[device.id];
      delete rowBusy[device.id];
    } catch (e) {
      console.error("Delete failed:", e);
    }
  }

  // ─── Import XML ──────────────────────────────────────────────────────────────

  function openImportModal() {
    importPassword = "";
    importError = "";
    importBusy = false;
    showImportModal = true;
  }

  function closeImportModal() {
    showImportModal = false;
  }

  async function handleImportConfirm() {
    importBusy = true;
    importError = "";
    try {
      const selected = await open({
        title: "Select Dahua Config XML",
        filters: [{ name: "XML Files", extensions: ["xml"] }],
        multiple: false,
        directory: false,
      });
      if (!selected) {
        importBusy = false;
        return;
      }
      const filePath = typeof selected === "string" ? selected : selected;
      const imported = await importXml(filePath as string, importPassword);
      $devices = await getDevices(); // refresh full list
      showImportModal = false;
      alert(`Successfully imported ${imported.length} device(s).`);
    } catch (e: any) {
      importError = String(e);
    } finally {
      importBusy = false;
    }
  }

  // ─── Helpers ─────────────────────────────────────────────────────────────────

  function enabledChannelCount(device: Device): number {
    return device.channels.filter((c) => c.enabled).length;
  }
</script>

<!-- ─── Import XML Modal ──────────────────────────────────────────────────────── -->
{#if showImportModal}
  <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-static-element-interactions -->
  <div class="overlay" on:click|self={closeImportModal}>
    <div class="modal" role="dialog" aria-modal="true">
      <div class="modal-header">
        <h2>Import Dahua Config XML</h2>
        <button class="close-btn" on:click={closeImportModal} aria-label="Close">&#x2715;</button>
      </div>
      <div class="modal-body">
        <p class="import-hint">
          Dahua XML exports encrypt device passwords. Enter the password used during export to decrypt them.
          Leave blank if the XML was exported without password protection.
        </p>
        <div class="field">
          <label for="xml-password">XML Export Password</label>
          <input
            id="xml-password"
            type="password"
            bind:value={importPassword}
            placeholder="Leave blank if none"
            autocomplete="off"
          />
        </div>
        {#if importError}
          <p class="error-msg">{importError}</p>
        {/if}
        <div class="modal-footer">
          <button on:click={closeImportModal} disabled={importBusy}>Cancel</button>
          <button class="primary" on:click={handleImportConfirm} disabled={importBusy}>
            {importBusy ? "Importing…" : "Choose File & Import"}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<!-- ─── Device Form Modal ─────────────────────────────────────────────────────── -->
{#if showForm}
  <DeviceForm
    initial={formInitial}
    mode={formMode}
    on:submit={handleFormSubmit}
    on:cancel={handleFormCancel}
  />
{/if}

<!-- ─── Main Screen ───────────────────────────────────────────────────────────── -->
<div class="device-manager">
  <!-- Header -->
  <div class="header">
    <div class="header-left">
      <h1>Devices</h1>
      {#if go2rtcStatus !== null}
        <span class="badge" class:badge-ok={go2rtcStatus.running} class:badge-off={!go2rtcStatus.running}>
          go2rtc: {go2rtcStatus.running ? `running (${go2rtcStatus.stream_count} streams)` : "stopped"}
        </span>
      {/if}
    </div>
    <div class="header-actions">
      <button on:click={openImportModal}>&#x1F4C5; Import XML</button>
      <button class="primary" on:click={openAddForm}>+ Add Device</button>
      <div class="divider"></div>
      <button
        on:click={handleStartGo2Rtc}
        disabled={go2rtcBusy || (go2rtcStatus?.running ?? false)}
        title={go2rtcStatus?.running ? "go2rtc is already running" : "Start go2rtc"}
      >
        &#x25B6; Start go2rtc
      </button>
      <button
        on:click={handleRestartGo2Rtc}
        disabled={go2rtcBusy}
        title="Restart go2rtc container"
      >
        &#x21BA; Restart go2rtc
      </button>
    </div>
  </div>

  <!-- Table -->
  <div class="table-container">
    {#if loading}
      <div class="empty-state">Loading devices…</div>
    {:else if $devices.length === 0}
      <div class="empty-state">
        <p>No devices added yet.</p>
        <button class="primary" on:click={openAddForm} style="margin-top: 12px;">+ Add your first device</button>
      </div>
    {:else}
      <table>
        <thead>
          <tr>
            <th>Name</th>
            <th>IP Address</th>
            <th>Port</th>
            <th>Username</th>
            <th>Channels</th>
            <th>Status</th>
            <th>Actions</th>
          </tr>
        </thead>
        <tbody>
          {#each $devices as device (device.id)}
            <tr>
              <td class="device-name">{device.name}</td>
              <td class="mono">{device.ip}</td>
              <td class="mono">{device.port}</td>
              <td>{device.username}</td>
              <td>
                {#if device.channels.length > 0}
                  <span class="ch-count">{enabledChannelCount(device)}/{device.channels.length}</span>
                {:else}
                  <span class="text-muted">—</span>
                {/if}
              </td>
              <td>
                {#if rowStatus[device.id]}
                  <span class="status-badge" class:status-ok={rowStatus[device.id].ok} class:status-err={!rowStatus[device.id].ok}>
                    {rowStatus[device.id].msg}
                  </span>
                {:else}
                  <span class="text-muted">—</span>
                {/if}
              </td>
              <td>
                <div class="row-actions">
                  <button
                    class="action-btn"
                    on:click={() => handleTest(device)}
                    disabled={!!rowBusy[device.id]}
                    title="Test connection"
                  >
                    {rowBusy[device.id] ? "…" : "Test"}
                  </button>
                  <button
                    class="action-btn"
                    on:click={() => handleDetect(device)}
                    disabled={!!rowBusy[device.id]}
                    title="Auto-detect channels"
                  >
                    Detect Ch
                  </button>
                  <button
                    class="action-btn"
                    on:click={() => openEditForm(device)}
                    title="Edit device"
                  >
                    Edit
                  </button>
                  <button
                    class="action-btn danger"
                    on:click={() => handleDelete(device)}
                    title="Delete device"
                  >
                    Delete
                  </button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</div>

<style>
  .device-manager {
    display: flex;
    flex-direction: column;
    height: 100%;
    gap: 0;
  }

  /* ── Header ── */
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px 16px;
    flex-shrink: 0;
    flex-wrap: wrap;
    gap: 12px;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .header-left h1 {
    font-size: 20px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .divider {
    width: 1px;
    height: 24px;
    background: var(--border);
    margin: 0 4px;
  }

  /* ── Badges ── */
  .badge {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 12px;
    font-weight: 500;
  }

  .badge-ok {
    background: rgba(102, 187, 106, 0.15);
    color: var(--success);
    border: 1px solid rgba(102, 187, 106, 0.3);
  }

  .badge-off {
    background: rgba(106, 106, 122, 0.15);
    color: var(--text-muted);
    border: 1px solid var(--border);
  }

  /* ── Table container ── */
  .table-container {
    flex: 1;
    overflow-y: auto;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 200px;
    color: var(--text-muted);
    font-size: 14px;
  }

  /* ── Table cells ── */
  .device-name {
    font-weight: 600;
    color: var(--text-primary);
  }

  .mono {
    font-family: "JetBrains Mono", "Fira Code", monospace;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .text-muted {
    color: var(--text-muted);
  }

  .ch-count {
    font-size: 12px;
    background: rgba(79, 195, 247, 0.12);
    color: var(--accent);
    border-radius: var(--radius-sm);
    padding: 2px 7px;
    font-variant-numeric: tabular-nums;
  }

  /* ── Status badge ── */
  .status-badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    white-space: nowrap;
  }

  .status-ok {
    background: rgba(102, 187, 106, 0.15);
    color: var(--success);
  }

  .status-err {
    background: rgba(239, 83, 80, 0.15);
    color: var(--danger);
  }

  /* ── Row actions ── */
  .row-actions {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .action-btn {
    padding: 4px 10px;
    font-size: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-hover);
    color: var(--text-secondary);
    transition: background 0.15s, color 0.15s;
    white-space: nowrap;
  }

  .action-btn:hover:not(:disabled) {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .action-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .action-btn.danger {
    background: rgba(239, 83, 80, 0.12);
    color: var(--danger);
  }

  .action-btn.danger:hover:not(:disabled) {
    background: var(--danger);
    color: #fff;
  }

  /* ── Import Modal ── */
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    backdrop-filter: blur(2px);
  }

  .modal {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    width: 460px;
    max-width: calc(100vw - 48px);
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 18px 20px 14px;
    border-bottom: 1px solid var(--border);
  }

  .modal-header h2 {
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .close-btn {
    background: transparent;
    color: var(--text-muted);
    padding: 4px 8px;
    font-size: 16px;
    line-height: 1;
  }

  .close-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .modal-body {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .import-hint {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.6;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.4px;
  }

  input {
    width: 100%;
  }

  .error-msg {
    font-size: 12px;
    color: var(--danger);
    background: rgba(239, 83, 80, 0.08);
    border-radius: var(--radius-sm);
    padding: 6px 10px;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    margin-top: 4px;
  }
</style>
