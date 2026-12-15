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
        builder.icon_templated(tauri::include_image!("icons/tray-mac.png"))
    }
    #[cfg(not(target_os = "macos"))]
    match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    }
}

/// Plays one chime and returns when it has finished.
pub fn play_chime(name: &str) {
    #[cfg(target_os = "macos")]
    {
        let file = match name {
            "bell" => "Hero",
            "alert" => "Funk",
            "soft" => "Tink",
            _ => "Glass",
        };
        let _ = Command::new("afplay")
            .arg(format!("/System/Library/Sounds/{file}.aiff"))
            .status();
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Media::Audio::{
            PlaySoundW, SND_ALIAS, SND_FILENAME, SND_NODEFAULT, SND_SYNC,
        };
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let file = match name {
            "bell" => "chimes.wav",
            "alert" => "Alarm02.wav",
            "soft" => "Windows Ding.wav",
            _ => "Windows Notify Calendar.wav",
        };
        let path = wide(&format!(r"{root}\Media\{file}"));
        let alias = wide("SystemAsterisk");
        // SAFETY: both buffers are NUL-terminated and outlive the calls.
        unsafe {
            if PlaySoundW(
                path.as_ptr(),
                std::ptr::null_mut(),
                SND_FILENAME | SND_NODEFAULT | SND_SYNC,
            ) == 0
            {
                PlaySoundW(alias.as_ptr(), std::ptr::null_mut(), SND_ALIAS | SND_SYNC);
            }
        }
    }
}

pub fn stop_chime() {
    #[cfg(windows)]
    // SAFETY: a null sound stops whatever this process is playing.
    unsafe {
        windows_sys::Win32::Media::Audio::PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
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
