<script lang="ts">
  import { api, type AppInfo, type CalendarState, type Theme } from "../services/api";
  import { displayShortcut, toAccelerator } from "../utils/shortcut";

  let {
    info = $bindable(),
    calendar,
    quit,
  }: { info: AppInfo; calendar?: CalendarState; quit: () => void } = $props();

  const mac = navigator.userAgent.includes("Mac");
  let recording = $state(false);
  let busy = $state("");
  let error = $state("");

  async function attempt(action: () => Promise<unknown>, label = "") {
    busy = label;
    try {
      await action();
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  function record(e: KeyboardEvent) {
    if (!recording || e.key === "Tab") return;
    e.preventDefault();
    if (e.key === "Escape") {
      recording = false;
      return;
    }
    const shortcut = toAccelerator(e);
    if (!shortcut) return;
    recording = false;
    attempt(async () => {
      await api.setShortcut(shortcut);
      info.settings.shortcut = shortcut;
      info.startupError = null;
    });
  }

  function setTheme(theme: Theme) {
    attempt(async () => {
      await api.setTheme(theme);
      info.settings.theme = theme;
    });
  }

  const lastSync = $derived(
    calendar?.lastSync ? new Date(calendar.lastSync).toLocaleString() : "never",
  );
</script>

<section>
  <div class="card">
    <div class="row">
      <span>Show / hide shortcut</span>
      <button onclick={() => (recording = true)} onkeydown={record} onblur={() => (recording = false)}>
        {recording ? "Press keys…" : displayShortcut(info.settings.shortcut, mac)}
      </button>
    </div>
    <label class="row">
      <span>Appearance</span>
      <select value={info.settings.theme} onchange={(e) => setTheme(e.currentTarget.value as Theme)}>
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </select>
    </label>
  </div>

  <div class="card">
    {#if calendar?.status === "not_configured"}
      <span>Google Calendar<small>Not set up in this build.</small></span>
    {:else if calendar?.status === "disconnected"}
      <div class="row">
        <span>Google Calendar<small>Read-only. Names your notes after meetings.</small></span>
        <button class="primary" disabled={!!busy} onclick={() => attempt(api.calendarConnect, "connect")}>
          {busy === "connect" ? "Waiting for browser…" : "Connect"}
        </button>
      </div>
    {:else if calendar}
      <span>
        Google Calendar
        <small>{calendar.account ?? "Connected"} · last synced {lastSync}</small>
      </span>
      {#if calendar.error}<p class="error">{calendar.error}</p>{/if}
      <div class="actions">
        {#if calendar.status === "reconnect"}
          <button class="primary" disabled={!!busy} onclick={() => attempt(api.calendarConnect, "connect")}>
            Reconnect
          </button>
        {:else}
          <button disabled={!!busy} onclick={() => attempt(api.calendarSync, "sync")}>
            {busy === "sync" ? "Syncing…" : "Sync now"}
          </button>
        {/if}
        <button disabled={!!busy} onclick={() => attempt(api.calendarDisconnect, "disconnect")}>
          Disconnect
        </button>
      </div>
    {/if}
  </div>

  <div class="card">
    <div class="row">
      <span>Notes folder<small>{info.notesDir}</small></span>
      <button onclick={() => attempt(api.openNotesFolder)}>Open</button>
    </div>
  </div>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="row about">
    <small>
      Version {info.version}. Notes stay on this computer and are kept forever.
      Launch at startup, folder choice and retention are coming later.
    </small>
    <button onclick={quit}>Quit</button>
  </div>
</section>
