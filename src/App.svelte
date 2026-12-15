<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow, PhysicalSize } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Icon from "./lib/components/Icon.svelte";
  import NotesPanel from "./lib/components/NotesPanel.svelte";
  import SettingsPanel from "./lib/components/SettingsPanel.svelte";
  import { api, type AppInfo, type CalendarState } from "./lib/services/api";

  let info = $state<AppInfo>();
  let calendar = $state<CalendarState>();
  let loadError = $state("");
  let showSettings = $state(false);
  let notes = $state<NotesPanel>();

  // Settings is taller than the notes panel: the window grows while it is open, then goes back.
  let heightBefore = 0;
  async function fitSettings(open: boolean) {
    const win = getCurrentWindow();
    const [scale, size] = await Promise.all([win.scaleFactor(), win.innerSize()]);
    if (open && size.height < Math.round(600 * scale)) {
      heightBefore = size.height;
      await win.setSize(new PhysicalSize(size.width, Math.round(600 * scale)));
    } else if (!open && heightBefore) {
      await win.setSize(new PhysicalSize(size.width, heightBefore));
      heightBefore = 0;
    }
  }

  let sync = $state<"idle" | "busy" | "done">("idle");
  const linked = $derived(calendar?.status === "connected" || calendar?.status === "reconnect");
  const syncHint = $derived(
    calendar?.status === "reconnect"
      ? "Sign-in expired: reconnect in Settings"
      : (calendar?.error ??
          (calendar?.lastSync
            ? `Sync calendar (last ${new Date(calendar.lastSync).toLocaleTimeString([], { timeStyle: "short" })})`
            : "Sync calendar")),
  );

  async function syncNow() {
    if (calendar?.status === "reconnect") {
      showSettings = true;
      return;
    }
    sync = "busy";
    // Long enough to be seen, even when Google answers instantly.
    await Promise.all([api.calendarSync(), new Promise((r) => setTimeout(r, 500))]);
    await loadCalendar();
    sync = calendar?.error ? "idle" : "done";
    setTimeout(() => (sync = "idle"), 1500);
  }

  $effect(() => {
    const theme = info?.settings.theme ?? "system";
    if (theme === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  });

  const loadCalendar = () => api.calendarState().then((c) => (calendar = c));

  // Wake up exactly when a meeting starts or ends, instead of polling.
  $effect(() => {
    if (!calendar?.nextChange) return;
    const wait = new Date(calendar.nextChange).getTime() - Date.now();
    const timer = setTimeout(loadCalendar, Math.max(wait, 1000));
    return () => clearTimeout(timer);
  });

  onMount(() => {
    api.appInfo().then((i) => (info = i), (e) => (loadError = String(e)));
    loadCalendar();
    const listeners = [
      listen("calendar-changed", loadCalendar),
      listen("quit-requested", quit),
      listen<string>("meeting-choice", async (e) => {
        await loadCalendar();
        notes?.choose(e.payload);
      }),
      listen("panel-shown", () => {
        loadCalendar();
        if (!showSettings) notes?.shown();
      }),
    ];
    return () => listeners.forEach((l) => l.then((unlisten) => unlisten()));
  });

  function toggleSettings() {
    showSettings = !showSettings;
    fitSettings(showSettings);
    if (!showSettings) requestAnimationFrame(() => notes?.focus());
  }

  async function hide() {
    await notes?.flush();
    await api.hidePanel();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    if (e.key === "Escape") {
      e.preventDefault();
      if (showSettings) toggleSettings();
      else hide();
    } else if (e.key === "," && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      toggleSettings();
    }
  }

  async function quit() {
    // Stay open if the last note could not be written; the panel shows why.
    if ((await notes?.flush()) === false) toggleSettings();
    else await api.quit();
  }
</script>

<svelte:window {onkeydown} onblur={() => notes?.flush()} />

<main>
  <header data-tauri-drag-region>
    <div class="side" data-tauri-drag-region>
      <button class="traffic" onclick={hide} aria-label="Hide" title="Hide (Esc)">
        <svg viewBox="0 0 8 8" aria-hidden="true"><path d="M1.5 1.5l5 5M6.5 1.5l-5 5" /></svg>
      </button>
    </div>
    <strong data-tauri-drag-region>{showSettings ? "Settings" : "Quick Notes"}</strong>
    <div class="side end" data-tauri-drag-region>
      {#if showSettings}
        <button class="done" onclick={toggleSettings} title="Back to notes (Esc)">Done</button>
      {:else}
        {#if linked}
          <button
            class="icon"
            class:spin={sync === "busy"}
            class:warn={calendar?.error || calendar?.status === "reconnect"}
            disabled={sync === "busy"}
            onclick={syncNow}
            aria-label="Sync calendar"
            title={syncHint}
          >
            <Icon name={sync === "done" ? "check" : "sync"} />
          </button>
        {/if}
        <button
          class="icon"
          onclick={() => api.openNotesFolder().catch((e) => (loadError = String(e)))}
          aria-label="Open notes folder"
          title="Open notes folder"
        >
          <Icon name="folder" />
        </button>
        <button class="icon" onclick={toggleSettings} aria-label="Settings" title="Settings">
          <Icon name="settings" />
        </button>
      {/if}
    </div>
  </header>

  {#if loadError || info?.startupError}
    <p class="error" role="alert">{loadError || info?.startupError}</p>
  {/if}

  <!-- Kept mounted so an unfinished note survives a visit to Settings. -->
  <div class="view" hidden={showSettings}>
    <NotesPanel bind:this={notes} {calendar} shortcut={info?.settings.shortcut} />
  </div>
  {#if showSettings && info}
    <SettingsPanel bind:info {calendar} {quit} />
  {/if}
</main>
