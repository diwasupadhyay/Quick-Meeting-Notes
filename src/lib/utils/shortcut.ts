export interface KeyPress {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Turns a keydown into a Tauri accelerator, or null if it isn't usable as a global shortcut. */
export function toAccelerator(e: KeyPress): string | null {
  if (!e.code || e.code === "Escape" || /^(Control|Shift|Alt|Meta|OS)/.test(e.code)) return null;
  // Shift alone would swallow ordinary typing system-wide.
  if (!e.ctrlKey && !e.altKey && !e.metaKey) return null;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"];
  return [...mods.filter(Boolean), e.code].join("+");
}

/** A global shortcut like these would break copy and paste everywhere, or never fire on a Mac. */
export function isReserved(accelerator: string, mac: boolean): boolean {
  const editing = new RegExp(`^${mac ? "Super" : "Ctrl"}\\+Key[ACVXZ]$`);
  return editing.test(accelerator) || (mac && /^Super\+(Space|Tab)$/.test(accelerator));
}

export function displayShortcut(accelerator: string, mac: boolean): string {
  const names: Record<string, string> = mac
    ? { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" }
    : { Super: "Win" };
  return accelerator
    .split("+")
    .map((part) => names[part] ?? part.replace(/^(Key|Digit)/, ""))
    .join(mac ? " " : " + ");
}
