use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::services::auth_service;
use crate::services::calendar_service::{Calendar, Snapshot, SYNC_EVERY_MINUTES};
use crate::window;

fn announce(app: &AppHandle) {
    let _ = app.emit("calendar-changed", ());
}

fn sync_and_announce(app: &AppHandle) {
    app.state::<Calendar>().sync();
    announce(app);
}

/// Syncs at startup and then every half hour. Does nothing until a calendar is connected.
pub fn start_schedule(app: AppHandle) {
    thread::spawn(move || loop {
        sync_and_announce(&app);
        thread::sleep(Duration::from_secs(SYNC_EVERY_MINUTES as u64 * 60));
    });
}

/// Catches up after sleep, when the timer above may not have advanced.
pub fn sync_if_stale(app: &AppHandle) {
    if app.try_state::<Calendar>().is_some_and(|c| c.is_stale()) {
        let app = app.clone();
        thread::spawn(move || sync_and_announce(&app));
    }
}

#[tauri::command]
pub fn calendar_state(calendar: State<Calendar>) -> Snapshot {
    calendar.snapshot()
}

#[tauri::command(async)]
pub fn calendar_sync(app: AppHandle) {
    sync_and_announce(&app);
}

#[tauri::command(async)]
pub fn calendar_connect(app: AppHandle, calendar: State<Calendar>) -> Result<(), String> {
    // The always-on-top panel would otherwise cover Google's sign-in page.
    window::hide(&app);
    let result = calendar.connect();
    window::show(&app);
    announce(&app);
    result
}

#[tauri::command]
pub fn calendar_cancel_connect() {
    auth_service::cancel_sign_in();
}

#[tauri::command(async)]
pub fn calendar_disconnect(app: AppHandle, calendar: State<Calendar>) -> Result<(), String> {
    let result = calendar.disconnect();
    announce(&app);
    result
}
