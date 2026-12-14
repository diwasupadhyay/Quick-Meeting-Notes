<script lang="ts">
  import { api, type AppInfo, type CalendarState, type Theme } from "../services/api";
  import { displayShortcut, isReserved, toAccelerator } from "../utils/shortcut";

  let {
    info = $bindable(),
    calendar,
    quit,
  }: { info: AppInfo; calendar?: CalendarState; quit: () => void } = $props();

  const themes: Theme[] = ["system", "light", "dark"];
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
    if (!shortcut) {
      if (!/^(Control|Shift|Alt|Meta)/.test(e.code)) error = `Include ${mac ? "⌃, ⌥ or ⌘" : "Ctrl or Alt"}.`;
      return;
    }
    recording = false;
    if (isReserved(shortcut, mac)) {
      error = `${displayShortcut(shortcut, mac)} is needed by the system. Try another.`;
      return;
    }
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
    calendar?.lastSync
      ? new Date(calendar.lastSync).toLocaleTimeString([], { timeStyle: "short" })
      : "never",
  );
</script>

{#snippet signIn(label: string)}
  {#if busy === "connect"}
    <span class="actions">
      <small role="status">Waiting for browser…</small>
      <button onclick={api.calendarCancelConnect}>Cancel</button>
    </span>
  {:else}
    <button class="primary" disabled={!!busy} onclick={() => attempt(api.calendarConnect, "connect")}>
      {label}
    </button>
  {/if}
{/snippet}

<section>
  <div class="card">
    <div class="row">
      <span>Show / hide shortcut</span>
      <button
        onclick={(e) => {
          recording = true;
          // macOS web views don't focus a clicked button, so its keys would never arrive.
          e.currentTarget.focus();
        }}
        onkeydown={record} onblur={() => (recording = false)}>
        {recording ? "Press keys (Esc cancels)" : displayShortcut(info.settings.shortcut, mac)}
      </button>
    </div>
    <div class="row">
      <span>Appearance</span>
      <div class="segmented" role="group" aria-label="Appearance">
        {#each themes as theme (theme)}
          <button aria-pressed={info.settings.theme === theme} onclick={() => setTheme(theme)}>
            {theme}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <div class="card">
    {#if calendar?.status === "not_configured"}
      <span>Google Calendar<small>Not set up in this build.</small></span>
    {:else if calendar?.status === "disconnected"}
      <div class="row">
        <span>Google Calendar<small>Read-only. Names your notes after meetings.</small></span>
        {@render signIn("Connect")}
      </div>
    {:else if calendar}
      <div class="row">
        <span>Google Calendar<small class="clip">{calendar.account ?? "Connected"} · synced {lastSync}</small></span>
        {#if calendar.status === "reconnect"}
          {@render signIn("Reconnect")}
        {:else}
          <button disabled={!!busy} onclick={() => attempt(api.calendarDisconnect, "disconnect")}>
            Disconnect
          </button>
        {/if}
      </div>
      {#if calendar.error}<p class="error">{calendar.error}</p>{/if}
    {/if}
  </div>

  <div class="card">
    <div class="row">
      <span>Notes folder<small class="clip" title={info.notesDir}>{info.notesDir}</small></span>
      <button onclick={() => attempt(api.openNotesFolder)}>Open</button>
    </div>
  </div>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="row about">
    <small>Version {info.version} · Notes stay on this computer.</small>
    <button onclick={quit}>Quit</button>
  </div>
</section>
