//! The reminder cards. "Starting soon" cards sit in a screen corner; the "which meeting are you
//! in?" question appears in the middle of the screen. Each is a small window made when there is
//! something to show and destroyed when there is not, so it costs nothing while idle.

use std::sync::Mutex;
use std::time::Duration;

use chrono::Utc;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder,
};

use crate::services::reminder_service::{Card, Kind};
use crate::sound::Sound;

const MARGIN: f64 = 14.0;
/// Room around a card so its outline is not cut off by the window edge.
const PAD: f64 = 4.0;
const GAP: f64 = 8.0;
const MAX_CARDS: usize = 3;
/// How long a card stays when the sound is off, and how long the question waits for an answer.
const QUIET_SECS: u32 = 30;
const ASK_SECS: u32 = 30;

#[derive(Default)]
pub struct Toasts {
    cards: Mutex<Vec<Card>>,
    sound: Sound,
}

impl Toasts {
    pub fn cards(&self) -> Vec<Card> {
        self.cards.lock().unwrap().clone()
    }
}

fn label(kind: Kind) -> &'static str {
    if kind == Kind::Ended {
        "prompt"
    } else {
        "toast"
    }
}

fn width(kind: Kind) -> f64 {
    if kind == Kind::Ended {
        420.0
    } else {
        360.0
    }
}

fn height(kind: Kind, count: usize) -> f64 {
    let each = if kind == Kind::Ended { 172.0 } else { 118.0 };
    PAD + each * count as f64 + GAP * count.saturating_sub(1) as f64
}

pub fn push(app: &AppHandle, new: Vec<Card>, sound_name: &str, sound_secs: u32) {
    let toasts = app.state::<Toasts>();
    let now = Utc::now();
    let mut lives = Vec::new();
    let mut ring = false;
    {
        let mut cards = toasts.cards.lock().unwrap();
        for mut card in new {
            // A card lasts as long as its sound does; the question waits a fixed while.
            let life = match card.kind {
                Kind::Ended => ASK_SECS,
                Kind::Starting if sound_secs > 0 => sound_secs,
                Kind::Starting => QUIET_SECS,
            };
            ring |= card.kind == Kind::Starting && sound_secs > 0 && sound_name != "off";
            card.expires_at = now + chrono::Duration::seconds(life.into());
            lives.push((card.key.clone(), life));
            cards.retain(|c| c.key != card.key);
            cards.push(card);
        }
        let extra = cards.len().saturating_sub(MAX_CARDS);
        cards.drain(..extra);
    }
    if ring {
        toasts.sound.start(sound_secs, sound_name);
    }
    for (key, life) in lives {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(life.into()));
            expire(&app, &key);
        });
    }
    refresh(app);
}

/// An unanswered question settles itself: you are taken to the next meeting.
fn expire(app: &AppHandle, key: &str) {
    let due = app
        .state::<Toasts>()
        .cards()
        .into_iter()
        .find(|c| c.key == key && c.expires_at <= Utc::now() + chrono::Duration::seconds(1));
    let Some(card) = due else { return };
    if let (Kind::Ended, Some(next)) = (card.kind, &card.next) {
        let _ = app.emit_to("main", "meeting-choice", next.id.clone());
    }
    dismiss(app, key);
}

pub fn dismiss(app: &AppHandle, key: &str) {
    let toasts = app.state::<Toasts>();
    let ringing = {
        let mut cards = toasts.cards.lock().unwrap();
        cards.retain(|c| c.key != key);
        cards.iter().any(|c| c.kind == Kind::Starting)
    };
    if !ringing {
        toasts.sound.stop();
    }
    refresh(app);
}

/// Top right on macOS, under the menu bar; bottom right on Windows, above the taskbar. The
/// question goes in the middle of the screen.
fn place(app: &AppHandle, kind: Kind, h: f64) -> (f64, f64) {
    let Ok(Some(screen)) = app.primary_monitor() else {
        return (MARGIN, MARGIN);
    };
    let scale = screen.scale_factor();
    let area = screen.work_area();
    let left = f64::from(area.position.x) / scale;
    let top = f64::from(area.position.y) / scale;
    let w = f64::from(area.size.width) / scale;
    let screen_h = f64::from(area.size.height) / scale;
    let box_w = width(kind) + PAD;
    if kind == Kind::Ended {
        return (left + (w - box_w) / 2.0, top + (screen_h - h) / 2.0);
    }
    let y = if cfg!(target_os = "macos") {
        top + MARGIN - PAD / 2.0
    } else {
        top + screen_h - h - MARGIN + PAD / 2.0
    };
    (left + w - box_w - MARGIN + PAD / 2.0, y)
}

fn refresh(app: &AppHandle) {
    let all = app.state::<Toasts>().cards();
    for kind in [Kind::Starting, Kind::Ended] {
        let count = all.iter().filter(|c| c.kind == kind).count();
        let window = app.get_webview_window(label(kind));
        if count == 0 {
            if let Some(window) = window {
                let _ = window.destroy();
            }
            continue;
        }
        let (w, h) = (width(kind) + PAD, height(kind, count));
        let (x, y) = place(app, kind, h);
        if let Some(window) = window {
            let _ = window.set_size(LogicalSize::new(w, h));
            let _ = window.set_position(LogicalPosition::new(x, y));
            let _ = window.emit("toast-cards", all.clone());
            continue;
        }
        // Never takes focus, so typing in the meeting app carries on undisturbed.
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut builder =
            WebviewWindowBuilder::new(app, label(kind), WebviewUrl::App("index.html".into()))
                .title(if kind == Kind::Ended {
                    "Which meeting?"
                } else {
                    "Meeting reminder"
                })
                .inner_size(w, h)
                .position(x, y)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible_on_all_workspaces(true)
                .focused(false)
                .focusable(false);
        // WebView2 refuses a second window whose browser arguments differ from the first's.
        #[cfg(windows)]
        if let Some(args) = app
            .config()
            .app
            .windows
            .first()
            .and_then(|w| w.additional_browser_args.as_deref())
        {
            builder = builder.additional_browser_args(args);
        }
        let built = builder.build();
        if let Err(e) = built {
            eprintln!("couldn't show the reminder: {e}");
        }
    }
}
