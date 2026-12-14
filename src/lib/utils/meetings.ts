/**
 * Which meeting new notes belong to. `choice` is what the user picked: a meeting id, `null` for
 * Unassigned, or `undefined` if they haven't. Overlapping meetings are never picked for them.
 */
export function selectMeeting<T extends { id: string }>(
  active: T[],
  choice: string | null | undefined,
): { meeting: T | null; needsChoice: boolean } {
  if (choice === null) return { meeting: null, needsChoice: false };
  const chosen = active.find((m) => m.id === choice);
  if (chosen) return { meeting: chosen, needsChoice: false };
  if (active.length === 1) return { meeting: active[0], needsChoice: false };
  return { meeting: null, needsChoice: active.length > 1 };
}

export const OVERRUN_MS = 60 * 60 * 1000;

/**
 * The meetings a note could belong to: those on the calendar now, plus the one last written in if
 * its scheduled time is over but the call may not be.
 */
export function withOverrun<T extends { id: string }>(
  active: T[],
  last: { meeting: T; at: number } | undefined,
  now: number,
): (T & { over?: boolean })[] {
  if (!last || now - last.at >= OVERRUN_MS || active.some((m) => m.id === last.meeting.id)) return active;
  return [...active, { ...last.meeting, over: true }];
}
