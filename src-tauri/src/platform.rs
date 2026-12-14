//! Everything that differs between operating systems.

use std::path::Path;
use std::process::Command;

#[cfg(target_os = "macos")]
pub const DEFAULT_SHORTCUT: &str = "Alt+Shift+Space";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Space";

/// On macOS, run without a Dock icon and let the panel appear over any Space.
pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        if let Some(window) = app.get_webview_window("main") {
            window.set_visible_on_all_workspaces(true)?;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

pub fn tray_icon(
    app: &tauri::App,
    builder: tauri::tray::TrayIconBuilder<tauri::Wry>,
) -> tauri::tray::TrayIconBuilder<tauri::Wry> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        builder
            .icon(tauri::include_image!("icons/tray-mac.png"))
            .icon_as_template(true)
    }
    #[cfg(not(target_os = "macos"))]
    match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    }
}

pub fn open_folder(path: &Path) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(path).spawn().map(|_| ())
}
