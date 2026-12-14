<script lang="ts">
  import { PhysicalSize } from "@tauri-apps/api/dpi";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick } from "svelte";
  import { api, type CalendarState, type Meeting } from "../services/api";
  import { selectMeeting, withOverrun } from "../utils/meetings";
  import { displayShortcut } from "../utils/shortcut";

  let { calendar, shortcut }: { calendar?: CalendarState; shortcut?: string } = $props();

  const mac = navigator.userAgent.includes("Mac");

  const MAX_HEIGHT = 560; // logical px; past this the textarea scrolls
  const DEBOUNCE_MS = 400;
  const RETRY_MS = 5000;
  const STALE_DRAFT_MS = 5 * 60 * 1000;

  let textarea: HTMLTextAreaElement;
  let history = $state<HTMLUListElement>();
  // Unique enough for one running app; avoids APIs that need a secure context.
  let counter = 0;
  const newId = () => `${Date.now()}-${++counter}`;
  let id = newId();
  let text = $state("");
  let time = "";
  let lastEdit = 0;
  let done = $state<{ time: string; text: string; meeting: string | null }[]>([]);
  let status = $state<"" | "Saving" | "Saved" | "Not saved">("");
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let dirty = false;
  // Saves run one at a time so an older one can never land after a newer one.
  let queue: Promise<boolean> = Promise.resolve(true);

  // shortcut: forgotten if the app restarts mid-call; persist it if that happens to anyone.
  let last = $state<{ meeting: Meeting; at: number }>();
  // Date.now() isn't reactive; the calendar is reloaded whenever the panel is shown.
  const active = $derived(
    withOverrun(
      calendar?.meetings ?? [],
      calendar?.status === "disconnected" ? undefined : last,
      Date.now(),
    ),
  );
  /** A pick only counts for the meetings it was made among; when they change, ask again. */
  let choice = $state<{ id: string | null; key: string }>();
  const activeKey = $derived(active.map((m) => m.id).sort().join());
  const selection = $derived(selectMeeting(active, choice?.key === activeKey ? choice.id : undefined));
  /** Fixed when typing starts, so a meeting ending mid-sentence doesn't move the note. */
  let draft = $state<Meeting | null>(null);
  const current = $derived(text ? draft : selection.meeting);
  const needsChoice = $derived(selection.needsChoice && !current);
  const ended = $derived((calendar?.recent ?? []).filter((m) => !active.some((a) => a.id === m.id)));
  const options = $derived.by(() => {
    const list = [...active, ...ended];
    return current && !list.some((m) => m.id === current.id) ? [current, ...list] : list;
  });

  function note(meeting: Meeting) {
    if (ended.some((m) => m.id === meeting.id)) return "ended";
    return active.some((m) => m.id === meeting.id && "over" in m && m.over) ? "running over" : meeting.time;
  }

  export function focus() {
    textarea.focus();
  }

  /** A note left untouched for a while is finished: what's typed next gets its own time. */
  export function shown() {
    if (text.trim() && Date.now() - lastEdit > STALE_DRAFT_MS) finish();
    focus();
  }

  async function finish() {
    const finished = text;
    // Keep the draft if it failed to save, or if more was typed while saving.
    if (!(await flush()) || text !== finished) return;
    done.push({ time, text: finished.trim(), meeting: draft?.title ?? null });
    text = "";
    status = "Saved";
    id = newId();
    await tick();
    history?.scrollTo({ top: history.scrollHeight });
  }

  /** Writes any pending text now. False means it could not be saved. */
  export function flush(): Promise<boolean> {
    clearTimeout(timer);
    queue = queue.then(async () => {
      if (!dirty) return true;
      dirty = false;
      try {
        const meeting = draft;
        time = await api.saveNote(id, text, meeting?.id ?? null);
        if (meeting) last = { meeting: { id: meeting.id, title: meeting.title, time: meeting.time }, at: Date.now() };
        error = "";
        status = dirty ? "Saving" : "Saved";
        return true;
      } catch (e) {
        dirty = true;
        error = String(e);
        status = "Not saved";
        clearTimeout(timer);
        timer = setTimeout(flush, RETRY_MS);
        return false;
      }
    });
    return queue;
  }

  function schedule() {
    dirty = true;
    lastEdit = Date.now();
    status = "Saving";
    clearTimeout(timer);
    timer = setTimeout(flush, DEBOUNCE_MS);
    grow();
  }

  function pick(value: string) {
    const picked = options.find((m) => m.id === value) ?? null;
    // Picking a finished meeting means the call is still going.
    if (picked && !active.some((m) => m.id === value)) last = { meeting: picked, at: Date.now() };
    choice = { id: picked?.id ?? null, key: activeKey };
    draft = picked;
    if (text) {
      dirty = true;
      flush();
    }
    focus();
  }

  // shortcut: grows only, never shrinks back; track the user's own height if that gets annoying.
  async function grow() {
    await tick();
    const overflow = textarea.scrollHeight - textarea.clientHeight;
    if (overflow <= 0) return;
    const appWindow = getCurrentWindow();
    const scale = await appWindow.scaleFactor();
    const size = await appWindow.innerSize();
    const height = Math.min(size.height + Math.ceil(overflow * scale), Math.round(MAX_HEIGHT * scale));
    if (height > size.height) await appWindow.setSize(new PhysicalSize(size.width, height));
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Enter" || e.shiftKey || e.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    if (text.trim()) finish();
  }

  onMount(focus);
</script>

<div class="meeting" class:ask={needsChoice} class:live={current}>
  <span class="dot" aria-hidden="true"></span>
  {#if options.length}
    <select
      aria-label="Meeting for this note"
      value={needsChoice ? "?" : (current?.id ?? "")}
      onchange={(e) => pick(e.currentTarget.value)}
    >
      {#if needsChoice}
        <option value="?" disabled>{active.length} meetings: choose one</option>
      {/if}
      {#each options as meeting (meeting.id)}
        <option value={meeting.id}>
          {meeting.title} · {note(meeting)}
        </option>
      {/each}
      <option value="">Unassigned Notes</option>
    </select>
  {:else}
    <span>Unassigned Notes</span>
    {#if calendar?.status === "reconnect"}
      <small>Reconnect calendar in Settings</small>
    {:else if calendar?.error}
      <small title={calendar.error}>Calendar offline</small>
    {/if}
  {/if}
</div>

{#if done.length}
  <ul bind:this={history} aria-label="Notes saved this session">
    {#each done as note}
      <li>
        <time>{note.time.slice(0, 5)}</time>
        <span title={note.meeting ?? "Unassigned Notes"}>{note.text}</span>
      </li>
    {/each}
  </ul>
{/if}

<div class="editor">
  <textarea
    bind:this={textarea}
    bind:value={text}
    oninput={schedule}
    onbeforeinput={() => {
      if (!text) draft = selection.meeting;
    }}
    {onkeydown}
    aria-label="Note"
    placeholder="What's worth remembering?"
  ></textarea>
</div>

{#if error}
  <p class="error" role="alert">{error} Your text is kept here and will be retried.</p>
{/if}

<footer>
  <span><kbd>↵</kbd> new note <kbd>⇧↵</kbd> new line {#if shortcut}<kbd>{displayShortcut(shortcut, mac)}</kbd> show / hide{/if}</span>
  <span class="status" class:bad={status === "Not saved"} role="status">{status}</span>
</footer>
