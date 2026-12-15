import { invoke } from "@tauri-apps/api/core";

export type Theme = "system" | "light" | "dark";

export interface Settings {
  shortcut: string;
  theme: Theme;
  reminders: boolean;
  reminder_lead_min: number;
  sound_secs: number;
  sound: string;
  sync_min: number;
}

export interface AppInfo {
  settings: Settings;
  notesDir: string;
  version: string;
  startupError: string | null;
}

export interface Meeting {
  id: string;
  title: string;
  time: string;
  ended?: boolean;
}

export interface CalendarState {
  status: "not_configured" | "disconnected" | "connected" | "reconnect";
  account: string | null;
  lastSync: string | null;
  error: string | null;
  /** Meetings happening right now. */
  meetings: Meeting[];
  /** Everything on today's calendar. */
  today: Meeting[];
  nextChange: string | null;
}

export interface Card {
  key: string;
  kind: "starting" | "ended";
  meeting: Meeting;
  /** For "ended": the meeting about to start. */
  next: Meeting | null;
  startsAt: string;
  expiresAt: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  /** Returns the note's timestamp. */
  saveNote: (id: string, text: string, meetingId: string | null) =>
    invoke<string>("save_note", { id, text, meetingId }),
  setShortcut: (shortcut: string) => invoke<void>("set_shortcut", { shortcut }),
  setTheme: (theme: Theme) => invoke<void>("set_theme", { theme }),
  openNotesFolder: () => invoke<void>("open_notes_folder"),
  hidePanel: () => invoke<void>("hide_panel"),
  quit: () => invoke<void>("quit"),
  setReminders: (enabled: boolean, lead: number, sound: number, tone: string) =>
    invoke<void>("set_reminders", { enabled, lead, sound, tone }),
  soundSample: (tone: string) => invoke<void>("sound_sample", { tone }),
  setSyncEvery: (minutes: number) => invoke<void>("set_sync_every", { minutes }),
  toastCards: () => invoke<Card[]>("toast_cards"),
  toastDismiss: (key: string) => invoke<void>("toast_dismiss", { key }),
  toastAction: (key: string, meetingId: string | null, open: boolean) =>
    invoke<void>("toast_action", { key, meetingId, open }),
  toastPreview: () => invoke<void>("toast_preview"),
  calendarState: () => invoke<CalendarState>("calendar_state"),
  calendarSync: () => invoke<void>("calendar_sync"),
  calendarConnect: () => invoke<void>("calendar_connect"),
  calendarCancelConnect: () => invoke<void>("calendar_cancel_connect"),
  calendarDisconnect: () => invoke<void>("calendar_disconnect"),
};
