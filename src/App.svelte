<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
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
      listen("panel-shown", () => {
        loadCalendar();
        if (!showSettings) notes?.shown();
      }),
    ];
    return () => listeners.forEach((l) => l.then((unlisten) => unlisten()));
  });

  function toggleSettings() {
    showSettings = !showSettings;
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
    <span class="logo" aria-hidden="true"></span>
    <strong class="title" data-tauri-drag-region>{showSettings ? "Settings" : "Quick Notes"}</strong>
    <button
      class="icon"
      onclick={toggleSettings}
      aria-label={showSettings ? "Back to notes" : "Settings"}
      title={showSettings ? "Back to notes (Esc)" : "Settings"}
    >
      <Icon name={showSettings ? "back" : "settings"} />
    </button>
    <button class="icon" onclick={hide} aria-label="Hide" title="Hide (Esc)">
      <Icon name="close" />
    </button>
  </header>

  {#if loadError || info?.startupError}
    <p class="error" role="alert">{loadError || info?.startupError}</p>
  {/if}

  <!-- Kept mounted so an unfinished note survives a visit to Settings. -->
  <div class="view" hidden={showSettings}>
    <NotesPanel bind:this={notes} {calendar} />
  </div>
  {#if showSettings && info}
    <SettingsPanel bind:info {calendar} {quit} />
  {/if}
</main>
