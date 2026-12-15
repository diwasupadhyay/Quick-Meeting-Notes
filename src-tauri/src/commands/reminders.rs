use chrono::{Duration, Utc};
use tauri::{AppHandle, Emitter, Manager, State};

use super::AppState;
use crate::services::calendar_service::Calendar;
use crate::services::reminder_service::{self, Brief, Card, Kind, Reminders};
use crate::services::settings_service;
use crate::{toast, window};

const IDLE: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// One thread that sleeps until the next reminder is due. It does nothing in between.
pub fn start_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        let wait = tick(&app);
        app.state::<Reminders>().plan.sleep(wait);
    });
}

fn tick(app: &AppHandle) -> std::time::Duration {
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    let lead = settings.reminder_lead_min;
    if !settings.reminders {
        return IDLE;
    }
    let now = Utc::now();
    let plan = reminder_service::plan(
        &app.state::<Calendar>().meetings(),
        Duration::minutes(lead.into()),
    );
    let reminders = app.state::<Reminders>();
    let cards = reminders.take_fireable(&plan, now);
    if !cards.is_empty() {
        toast::push(app, cards, &settings.sound, settings.sound_secs);
    }
    let Some(next) = reminders.next_wake(&plan, now) else {
        return IDLE;
    };
    let until = (next - now).to_std().unwrap_or_default();
    // shortcut: a Mac asleep through the wait can run late by up to the cap below; near a
    // reminder the cap is short. Use the OS wake notification if that proves too coarse.
    let cap = if until <= std::time::Duration::from_secs(300) {
        30
    } else {
        300
    };
    until.min(std::time::Duration::from_secs(cap))
}

#[tauri::command(async)]
pub fn toast_cards(toasts: State<toast::Toasts>) -> Vec<Card> {
    toasts.cards()
}

#[tauri::command(async)]
pub fn toast_dismiss(app: AppHandle, key: String) {
    toast::dismiss(&app, &key);
}

/// A button on a card: optionally pick a meeting for the notes panel, optionally open it.
#[tauri::command(async)]
pub fn toast_action(app: AppHandle, key: String, meeting_id: Option<String>, open: bool) {
    if let Some(id) = meeting_id {
        let _ = app.emit_to("main", "meeting-choice", id);
    }
    if open {
        window::show(&app);
    }
    toast::dismiss(&app, &key);
}

/// Shows a sample card, so the sound and the look can be checked.
#[tauri::command(async)]
pub fn toast_preview(app: AppHandle, state: State<AppState>) {
    let settings = state.settings.lock().unwrap().clone();
    let start = Utc::now() + Duration::minutes(settings.reminder_lead_min.into());
    let card = Card {
        key: format!("preview:{}", Utc::now().timestamp_millis()),
        kind: Kind::Starting,
        meeting: Brief {
            id: "preview".into(),
            title: "Sample meeting".into(),
            time: "Preview".into(),
        },
        next: None,
        starts_at: start,
        expires_at: start + Duration::minutes(5),
    };
    toast::push(&app, vec![card], &settings.sound, settings.sound_secs);
}

#[tauri::command]
pub fn set_reminders(
    state: State<AppState>,
    reminders: State<Reminders>,
    enabled: bool,
    lead: u32,
    sound: u32,
    tone: String,
) -> Result<(), String> {
    if ![1, 2, 5, 10].contains(&lead)
        || ![0, 10, 15, 25].contains(&sound)
        || !crate::sound::NAMES.contains(&tone.as_str())
    {
        return Err("That reminder setting isn't available.".into());
    }
    let mut settings = state.settings.lock().unwrap();
    (
        settings.reminders,
        settings.reminder_lead_min,
        settings.sound_secs,
        settings.sound,
    ) = (enabled, lead, sound, tone);
    settings_service::save(&state.settings_path, &settings)
        .map_err(|e| format!("Couldn't save settings: {e}"))?;
    reminders.plan.poke();
    Ok(())
}

/// Plays a sound once, so it can be chosen by ear.
#[tauri::command]
pub fn sound_sample(tone: String) {
    if tone != "off" && crate::sound::NAMES.contains(&tone.as_str()) {
        std::thread::spawn(move || crate::platform::play_chime(&tone));
    }
}

#[tauri::command]
pub fn set_sync_every(
    state: State<AppState>,
    reminders: State<Reminders>,
    minutes: u32,
) -> Result<(), String> {
    if ![15, 30, 60].contains(&minutes) {
        return Err("That interval isn't available.".into());
    }
    let mut settings = state.settings.lock().unwrap();
    settings.sync_min = minutes;
    settings_service::save(&state.settings_path, &settings)
        .map_err(|e| format!("Couldn't save settings: {e}"))?;
    reminders.sync.poke();
    Ok(())
}
