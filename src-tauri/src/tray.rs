//! The icon in the Windows system tray or the macOS menu bar.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter};

use crate::{commands, platform, window};

const ID: &str = "main";

fn tooltip(shortcut: &str) -> String {
    format!("Quick Meeting Notes ({shortcut} to show or hide)")
}

pub fn set_shortcut_hint(app: &AppHandle, shortcut: &str) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(tooltip(shortcut)));
    }
}

pub fn create(app: &App, shortcut: &str) -> tauri::Result<()> {
    let item = |id, label| MenuItem::with_id(app, id, label, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("toggle", "Show / Hide Notes")?,
            &item("folder", "Open Notes Folder")?,
            &item("quit", "Quit")?,
        ],
    )?;
    let builder = TrayIconBuilder::with_id(ID)
        .tooltip(tooltip(shortcut))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => window::toggle(app),
            "folder" => {
                if let Err(e) = commands::open_notes_folder(tauri::Manager::state(app)) {
                    eprintln!("{e}");
                }
            }
            // The page saves what is being typed before it quits.
            "quit" => {
                let _ = app.emit("quit-requested", ());
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::toggle(tray.app_handle());
            }
        });
    platform::tray_icon(app, builder).build(app)?;
    Ok(())
}
