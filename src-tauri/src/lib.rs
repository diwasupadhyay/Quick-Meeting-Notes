mod commands;
mod platform;
mod services;
mod sound;
mod toast;
mod tray;
mod window;

use std::sync::Mutex;

use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

use commands::AppState;
use services::{
    calendar_service::Calendar, notes_service::NotesStore, reminder_service::Reminders,
    settings_service,
};

pub fn run() {
    let app = tauri::Builder::default()
        // Must be first. A second copy would fight over the shortcut and the files.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::show(app)
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window::state_flags())
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    // Fires on release too; acting on both would undo the toggle.
                    if event.state() == ShortcutState::Pressed {
                        window::toggle(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::save_note,
            commands::set_shortcut,
            commands::set_theme,
            commands::open_notes_folder,
            commands::hide_panel,
            commands::quit,
            commands::calendar::calendar_state,
            commands::calendar::calendar_sync,
            commands::calendar::calendar_connect,
            commands::calendar::calendar_cancel_connect,
            commands::calendar::calendar_disconnect,
            commands::reminders::toast_cards,
            commands::reminders::toast_dismiss,
            commands::reminders::toast_action,
            commands::reminders::toast_preview,
            commands::reminders::set_reminders,
            commands::reminders::sound_sample,
            commands::reminders::set_sync_every,
        ])
        .on_window_event(|window, event| {
            // Only the notes panel hides; a reminder card just closes.
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window::hide(window.app_handle());
            }
        })
        .setup(|app| {
            let paths = app.path();
            let settings_path = paths.app_config_dir()?.join("settings.json");
            let notes = NotesStore::new(
                paths.document_dir()?.join("Quick Meeting Notes"),
                paths.app_data_dir()?.join("recovery-journal.json"),
            );
            let settings = settings_service::load(&settings_path);

            let mut errors = Vec::new();
            if let Err(e) = notes.recover() {
                errors.push(format!("Couldn't recover an unsaved note: {e}."));
            }
            platform::setup(app)?;
            if let Err(e) = window::register_shortcut(app.handle(), &settings.shortcut) {
                errors.push(e);
            }

            if let Err(e) = tray::create(app, &settings.shortcut) {
                errors.push(format!("Couldn't add the tray icon: {e}."));
            }

            app.manage(AppState {
                notes: Mutex::new(notes),
                settings: Mutex::new(settings),
                settings_path,
                startup_error: (!errors.is_empty()).then(|| errors.join(" ")),
            });
            // Shown before the calendar is managed, so only the schedule syncs at startup.
            window::show(app.handle());
            app.manage(Reminders::default());
            app.manage(toast::Toasts::default());
            app.manage(Calendar::load(
                app.path().app_data_dir()?.join("calendar.json"),
            ));
            commands::calendar::start_schedule(app.handle().clone());
            commands::reminders::start_scheduler(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Quick Meeting Notes");

    app.run(|_app, _event| {
        // Opening the app again from Finder or Spotlight.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            window::show(_app);
        }
    });
}
