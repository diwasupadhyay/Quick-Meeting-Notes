<script lang="ts">
  import { api, type AppInfo, type CalendarState, type Theme } from "../services/api";
  import { displayShortcut, isReserved, toAccelerator } from "../utils/shortcut";

  let {
    info = $bindable(),
    calendar,
    quit,
  }: { info: AppInfo; calendar?: CalendarState; quit: () => void } = $props();

  const themes: Theme[] = ["system", "light", "dark"];
  const leads = [1, 2, 5, 10];
  const sounds = [10, 15, 25];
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

  const tones = ["chime", "bell", "alert", "soft", "off"];
  const syncs = [15, 30, 60];

  function setReminders(enabled: boolean, lead: number, sound: number, tone: string) {
    attempt(async () => {
      await api.setReminders(enabled, lead, sound, tone);
      Object.assign(info.settings, { reminders: enabled, reminder_lead_min: lead, sound_secs: sound, sound: tone });
    });
  }

  function setSync(minutes: number) {
    attempt(async () => {
      await api.setSyncEvery(minutes);
      info.settings.sync_min = minutes;
    });
  }

  function setTheme(theme: Theme) {
    attempt(async () => {
      await api.setTheme(theme);
      info.settings.theme = theme;
    });
  }

  const s = $derived(info.settings);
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
    <div class="row">
      <span>Meeting reminders<small>A card in the corner before each meeting.</small></span>
      <button
        class="switch"
        role="switch"
        aria-checked={s.reminders}
        aria-label="Meeting reminders"
        onclick={() => setReminders(!s.reminders, s.reminder_lead_min, s.sound_secs, s.sound)}
      ></button>
    </div>
    {#if s.reminders}
      <div class="row">
        <span>Remind me before</span>
        <div class="segmented" role="group" aria-label="Minutes before">
          {#each leads as lead (lead)}
            <button
              aria-pressed={s.reminder_lead_min === lead}
              onclick={() => setReminders(true, lead, s.sound_secs, s.sound)}>{lead} min</button
            >
          {/each}
        </div>
      </div>
      <div class="row">
        <span>Card duration</span>
        <div class="segmented" role="group" aria-label="Card duration">
          {#each sounds as sound (sound)}
            <button
              aria-pressed={s.sound_secs === sound}
              onclick={() => setReminders(true, s.reminder_lead_min, sound, s.sound)}
              >{sound} s</button
            >
          {/each}
        </div>
      </div>
      <div class="row">
        <span>Alert tone</span>
        <div class="segmented" role="group" aria-label="Sound">
          {#each tones as tone (tone)}
            <button
              aria-pressed={s.sound === tone}
              onclick={() => {
                setReminders(true, s.reminder_lead_min, s.sound_secs, tone);
                if (tone !== "off") api.soundSample(tone);
              }}>{tone[0].toUpperCase() + tone.slice(1)}</button
            >
          {/each}
        </div>
      </div>
      <div class="row">
        <small>See and hear a sample.</small>
        <button onclick={() => attempt(api.toastPreview)}>Preview</button>
      </div>
    {/if}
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
      <div class="row">
        <span>Sync every</span>
        <div class="segmented" role="group" aria-label="Sync interval">
          {#each syncs as minutes (minutes)}
            <button aria-pressed={s.sync_min === minutes} onclick={() => setSync(minutes)}
              >{minutes === 60 ? "1 hr" : `${minutes} min`}</button
            >
          {/each}
        </div>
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
