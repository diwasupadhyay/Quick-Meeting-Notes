//! Showing and hiding the panel, and the global shortcut that does it.

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// Visibility is deliberately not remembered: the app decides that itself.
pub fn state_flags() -> StateFlags {
    StateFlags::POSITION | StateFlags::SIZE
}

pub fn save_position(app: &AppHandle) {
    if let Err(e) = app.save_window_state(state_flags()) {
        eprintln!("couldn't remember the window position: {e}");
    }
}

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(target_os = "macos")]
    let _ = app.show();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("panel-shown", ());
    crate::commands::calendar::sync_if_stale(app);
}

pub fn hide(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    save_position(app);
    let _ = window.hide();
    // Hand focus back to the meeting app.
    #[cfg(target_os = "macos")]
    let _ = app.hide();
}

/// Hides only when the panel is already in use; otherwise brings it to the keyboard.
pub fn toggle(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
        hide(app);
    } else {
        show(app);
    }
}

pub fn register_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| format!("{shortcut} can't be used. Another app may own it ({e})."))
}

/// Registers the new shortcut before dropping the old, so a conflict changes nothing.
pub fn change_shortcut(app: &AppHandle, old: &str, new: &str) -> Result<(), String> {
    if old == new && app.global_shortcut().is_registered(old) {
        return Ok(());
    }
    register_shortcut(app, new)?;
    if old != new && app.global_shortcut().is_registered(old) {
        let _ = app.global_shortcut().unregister(old);
    }
    Ok(())
}
