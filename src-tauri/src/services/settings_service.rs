use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::storage_service::{read_optional, write_atomic};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub shortcut: String,
    pub theme: Theme,
    pub reminders: bool,
    pub reminder_lead_min: u32,
    /// 0 turns the sound off.
    pub sound_secs: u32,
    pub sound: String,
    /// Minutes between calendar syncs.
    pub sync_min: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcut: crate::platform::DEFAULT_SHORTCUT.into(),
            theme: Theme::System,
            reminders: true,
            reminder_lead_min: 2,
            sound_secs: 15,
            sound: "chime".into(),
            sync_min: 30,
        }
    }
}

/// A damaged settings file falls back to defaults rather than blocking note-taking.
pub fn load(path: &Path) -> Settings {
    read_optional(path)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    write_atomic(path, &serde_json::to_string_pretty(settings)?)
}
