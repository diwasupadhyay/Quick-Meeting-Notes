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
