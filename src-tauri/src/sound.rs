//! The reminder chime: repeated for a set time, stopped when the card goes away.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::platform;

/// "off" keeps the cards and drops the sound.
pub const NAMES: [&str; 5] = ["chime", "bell", "alert", "soft", "off"];

#[derive(Default)]
pub struct Sound(Arc<AtomicU64>);

impl Sound {
    pub fn start(&self, seconds: u32, name: &str) {
        let id = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        let current = self.0.clone();
        let name = name.to_string();
        let until = Instant::now() + Duration::from_secs(seconds.into());
        std::thread::spawn(move || {
            while current.load(Ordering::SeqCst) == id && Instant::now() < until {
                platform::play_chime(&name);
                // A pause between chimes, cut short when stopped.
                for _ in 0..15 {
                    if current.load(Ordering::SeqCst) != id {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
    }

    pub fn stop(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        platform::stop_chime();
    }
}
