pub mod calendar;
pub mod reminders;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::services::calendar_service::Calendar;
use crate::services::notes_service::{NotesStore, Section};
use crate::services::reminder_service::Reminders;
use crate::services::settings_service::{self, Settings, Theme};
use crate::{platform, tray, window};

pub struct AppState {
    pub notes: Mutex<NotesStore>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub startup_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    settings: Settings,
    notes_dir: String,
    version: String,
    startup_error: Option<String>,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<AppState>) -> AppInfo {
    AppInfo {
        settings: state.settings.lock().unwrap().clone(),
        notes_dir: state.notes.lock().unwrap().dir.display().to_string(),
        version: app.package_info().version.to_string(),
        startup_error: state.startup_error.clone(),
    }
}

/// `async` keeps disk syncs off the UI thread. No `meeting_id` means Unassigned Notes.
#[tauri::command(async)]
pub fn save_note(
    state: State<AppState>,
    calendar: State<Calendar>,
    reminders: State<Reminders>,
    id: String,
    text: String,
    meeting_id: Option<String>,
) -> Result<String, String> {
    // A meeting that has since left the cache keeps the note where it already is.
    let section = match meeting_id.as_deref() {
        Some(meeting) => calendar.section_for(meeting),
        None => Some(Section::Unassigned),
    };
    let now = chrono::Local::now().naive_local();
    let in_meeting = matches!(section, Some(Section::Meeting { .. }));
    let time = state
        .notes
        .lock()
        .unwrap()
        .save(&id, &text, section, now)
        .map_err(|e| format!("Couldn't save the note: {e}."))?;
    // Remembered so "still in it?" is asked only about a meeting you wrote in.
    if let Some(meeting) = meeting_id.filter(|_| in_meeting && !text.trim().is_empty()) {
        reminders.note(&meeting);
    }
    Ok(time)
}

#[tauri::command]
pub fn set_shortcut(
    app: AppHandle,
    state: State<AppState>,
    shortcut: String,
) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap();
    window::change_shortcut(&app, &settings.shortcut, &shortcut)?;
    tray::set_shortcut_hint(&app, &shortcut);
    settings.shortcut = shortcut;
    settings_service::save(&state.settings_path, &settings)
        .map_err(|e| format!("Shortcut changed, but it couldn't be remembered: {e}"))
}

#[tauri::command]
pub fn set_theme(state: State<AppState>, theme: Theme) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap();
    settings.theme = theme;
    settings_service::save(&state.settings_path, &settings)
        .map_err(|e| format!("Couldn't save settings: {e}"))
}

#[tauri::command]
pub fn open_notes_folder(state: State<AppState>) -> Result<(), String> {
    let dir = state.notes.lock().unwrap().dir.clone();
    std::fs::create_dir_all(&dir)
        .and_then(|()| platform::open_folder(&dir))
        .map_err(|e| format!("Couldn't open the notes folder: {e}"))
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    window::hide(&app);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    window::save_position(&app);
    app.exit(0);
}
