<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { NewDevice } from "./types";

  export let initial: Partial<NewDevice> = {};
  export let mode: "add" | "edit" = "add";

  const dispatch = createEventDispatcher<{ submit: NewDevice; cancel: void }>();

  let name = initial.name ?? "";
  let ip = initial.ip ?? "";
  let port = initial.port ?? 37777;
  let username = initial.username ?? "admin";
  let password = initial.password ?? "";

  let errors: Record<string, string> = {};

  function validate(): boolean {
    errors = {};
    if (!name.trim()) errors.name = "Name is required";
    if (!ip.trim()) errors.ip = "IP address is required";
    if (!port || port < 1 || port > 65535) errors.port = "Port must be 1–65535";
    if (!username.trim()) errors.username = "Username is required";
    return Object.keys(errors).length === 0;
  }

  function handleSubmit() {
    if (!validate()) return;
    dispatch("submit", { name: name.trim(), ip: ip.trim(), port, username: username.trim(), password });
  }

  function handleCancel() {
    dispatch("cancel");
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") handleCancel();
  }
</script>

<svelte:window on:keydown={handleKeydown} />

<!-- svelte-ignore a11y-click-events-have-key-events a11y-no-static-element-interactions -->
<div class="overlay" on:click|self={handleCancel}>
  <div class="modal" role="dialog" aria-modal="true" aria-label={mode === "add" ? "Add Device" : "Edit Device"}>
    <div class="modal-header">
      <h2>{mode === "add" ? "Add Device" : "Edit Device"}</h2>
      <button class="close-btn" on:click={handleCancel} aria-label="Close">&#x2715;</button>
    </div>

    <form on:submit|preventDefault={handleSubmit} class="modal-body">
      <div class="field">
        <label for="dev-name">Name</label>
        <input
          id="dev-name"
          type="text"
          bind:value={name}
          placeholder="Front Door DVR"
          class:error={!!errors.name}
          autocomplete="off"
        />
        {#if errors.name}<span class="error-msg">{errors.name}</span>{/if}
      </div>

      <div class="row">
        <div class="field flex-3">
          <label for="dev-ip">IP Address</label>
          <input
            id="dev-ip"
            type="text"
            bind:value={ip}
            placeholder="192.168.1.100"
            class:error={!!errors.ip}
            autocomplete="off"
          />
          {#if errors.ip}<span class="error-msg">{errors.ip}</span>{/if}
        </div>
        <div class="field flex-1">
          <label for="dev-port">Port</label>
          <input
            id="dev-port"
            type="number"
            bind:value={port}
            min="1"
            max="65535"
            class:error={!!errors.port}
          />
          {#if errors.port}<span class="error-msg">{errors.port}</span>{/if}
        </div>
      </div>

      <div class="row">
        <div class="field flex-1">
          <label for="dev-username">Username</label>
          <input
            id="dev-username"
            type="text"
            bind:value={username}
            placeholder="admin"
            class:error={!!errors.username}
            autocomplete="off"
          />
          {#if errors.username}<span class="error-msg">{errors.username}</span>{/if}
        </div>
        <div class="field flex-1">
          <label for="dev-password">Password</label>
          <input
            id="dev-password"
            type="password"
            bind:value={password}
            placeholder="••••••••"
            autocomplete="new-password"
          />
        </div>
      </div>

      <div class="modal-footer">
        <button type="button" on:click={handleCancel}>Cancel</button>
        <button type="submit" class="primary">
          {mode === "add" ? "Add Device" : "Save Changes"}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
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
    width: 480px;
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

  input.error {
    border-color: var(--danger);
  }

  .error-msg {
    font-size: 11px;
    color: var(--danger);
  }

  .row {
    display: flex;
    gap: 12px;
  }

  .flex-1 { flex: 1; }
  .flex-3 { flex: 3; }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    margin-top: 4px;
  }
</style>
