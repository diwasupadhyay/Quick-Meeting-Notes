<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { api, type Card } from "./lib/services/api";

  // The same page serves two windows: the corner reminders and the centred question.
  const ask = getCurrentWindow().label === "prompt";

  let cards = $state<Card[]>([]);
  let now = $state(Date.now());
  // How long each card lasts, fixed when first seen, so its bar drains smoothly.
  const life: Record<string, number> = {};

  const mine = (all: Card[]) => {
    const list = all.filter((c) => (c.kind === "ended") === ask);
    for (const c of list) life[c.key] ??= Math.max(1, new Date(c.expiresAt).getTime() - Date.now());
    return list;
  };

  onMount(() => {
    api.appInfo().then(({ settings }) => {
      if (settings.theme !== "system") document.documentElement.dataset.theme = settings.theme;
    });
    api.toastCards().then((c) => (cards = mine(c)));
    const updates = listen<Card[]>("toast-cards", (e) => (cards = mine(e.payload)));
    const clock = setInterval(() => (now = Date.now()), 1000);
    return () => {
      clearInterval(clock);
      updates.then((stop) => stop());
    };
  });

  const left = (c: Card) => Math.max(0, Math.ceil((new Date(c.expiresAt).getTime() - now) / 1000));

  function heading(card: Card) {
    const minutes = Math.ceil((new Date(card.startsAt).getTime() - now) / 60000);
    return minutes > 0 ? `Starts in ${minutes} min` : "Starting now";
  }
</script>

<div class="stack" class:ask>
  {#each cards as card (card.key)}
    <article class:ask role="alert">
      <header>
        <span class="dot" aria-hidden="true"></span>
        <span class="when">{ask ? "Meeting changeover" : heading(card)}</span>
        {#if !ask}
          <span class="timer" title="Time left on this reminder">{left(card)} s</span>
        {/if}
        <button class="close" aria-label="Dismiss" title="Dismiss" onclick={() => api.toastDismiss(card.key)}>
          <svg viewBox="0 0 8 8" aria-hidden="true"><path d="M1.5 1.5l5 5M6.5 1.5l-5 5" /></svg>
        </button>
      </header>
      {#if ask && card.next}
        <strong class="title">{card.meeting.title} just ended</strong>
        <p class="sub">Which meeting are you in now?</p>
        <div class="choices">
          <button onclick={() => api.toastAction(card.key, card.meeting.id, false)}>
            <span class="name">Stay in {card.meeting.title}</span>
            <span class="time">{card.meeting.time}</span>
          </button>
          <button class="primary" onclick={() => api.toastAction(card.key, card.next!.id, false)}>
            <span class="name">{card.next.title}</span>
            <span class="time">{card.next.time}</span>
          </button>
        </div>
        <p class="auto">Moving to {card.next.title} in {left(card)} s</p>
      {:else}
        <strong class="title">{card.meeting.title}</strong>
        <div class="foot">
          <span class="time">{card.meeting.time}</span>
          <button class="primary" onclick={() => api.toastAction(card.key, card.meeting.id, true)}>
            Open notes
          </button>
        </div>
      {/if}
      <div class="bar"><i style="animation-duration:{life[card.key]}ms"></i></div>
    </article>
  {/each}
</div>

<style>
  :global(html body #app) { padding: 0; }
  .stack { display: flex; flex-direction: column; gap: 8px; padding: 2px; box-sizing: border-box; }
  article {
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 6px;
    height: 118px;
    padding: 11px 14px 14px;
    box-sizing: border-box;
    background: var(--bg);
    border-radius: 16px;
    box-shadow: 0 0 0 0.5px #00000055, inset 0 0 0 0.5px var(--line);
    animation: in 220ms cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  article.ask { height: 172px; }
  @keyframes in { from { opacity: 0; transform: translateY(8px) scale(0.98); } }
  header { display: flex; align-items: center; gap: 7px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
  .when { flex: 1; color: var(--muted); font-size: 12px; font-weight: 600; letter-spacing: 0.01em; }
  .timer { color: var(--muted); font-size: 11px; font-variant-numeric: tabular-nums; }
  .close { width: 20px; height: 20px; padding: 0; display: grid; place-items: center; border-radius: 50%; background: var(--fill); color: var(--muted); }
  .close svg { width: 8px; height: 8px; stroke: currentColor; stroke-width: 1.4; stroke-linecap: round; }
  .title { font-size: 15px; line-height: 1.3; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub { color: var(--muted); }
  .foot { display: flex; align-items: center; justify-content: space-between; margin-top: auto; }
  .time { color: var(--muted); font-size: 12px; }
  .choices { display: flex; gap: 8px; }
  .choices button { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 7px 10px; text-align: left; }
  .choices .name { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .choices .primary .time { color: inherit; opacity: 0.7; }
  .auto { margin-top: auto; color: var(--muted); font-size: 12px; text-align: center; }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: var(--fill); }
  .bar i { display: block; height: 100%; background: var(--accent); transform-origin: left; animation: drain linear forwards; }
  @keyframes drain { to { transform: scaleX(0); } }
  @media (prefers-reduced-motion: reduce) { article { animation: none; } }
</style>
