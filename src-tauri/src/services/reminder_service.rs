//! When to show a reminder card, and the state the scheduler keeps between wake-ups.
//! The planning is pure (no clock, no windows) so it can be tested.

use std::collections::HashSet;
use std::sync::{Condvar, Mutex};

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use super::calendar_service::Meeting;

/// How long after its end time the "still in it?" question is worth asking.
const ENDED_WINDOW: Duration = Duration::minutes(3);
/// The question is only asked when another meeting begins within this long of the end.
const NEXT_WITHIN: Duration = Duration::minutes(15);
/// "Writing in a meeting" is remembered for this long.
const NOTE_MEMORY: Duration = Duration::minutes(60);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Starting,
    Ended,
}

#[derive(Clone, Debug, Serialize)]
pub struct Brief {
    pub id: String,
    pub title: String,
    pub time: String,
}

impl From<&Meeting> for Brief {
    fn from(m: &Meeting) -> Self {
        Self {
            id: m.id.clone(),
            title: m.title.clone(),
            time: m.time_range(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub key: String,
    pub kind: Kind,
    pub meeting: Brief,
    /// For `Ended`: the meeting that is about to start.
    pub next: Option<Brief>,
    pub starts_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

pub struct Due {
    pub at: DateTime<Utc>,
    /// Past this the moment is gone (the computer was asleep, say) and it is skipped.
    pub until: DateTime<Utc>,
    pub card: Card,
}

/// Every reminder the calendar could produce; which ones fire is decided by `fireable`.
pub fn plan(meetings: &[Meeting], lead: Duration) -> Vec<Due> {
    let mut out = Vec::new();
    for m in meetings {
        out.push(Due {
            at: m.start - lead,
            until: m.start + Duration::minutes(1),
            card: Card {
                key: format!("start:{}:{}", m.id, m.start.timestamp()),
                kind: Kind::Starting,
                meeting: m.into(),
                next: None,
                starts_at: m.start,
                expires_at: m.start + Duration::minutes(5),
            },
        });
        let next = meetings
            .iter()
            .filter(|n| {
                n.id != m.id
                    && n.start > m.end - Duration::minutes(1)
                    && n.start <= m.end + NEXT_WITHIN
            })
            .min_by_key(|n| n.start);
        if let Some(next) = next {
            // Back to back: asked at the end. With a gap: just before the next one begins.
            let at = m.end.max(next.start - Duration::seconds(30));
            out.push(Due {
                at,
                until: at + ENDED_WINDOW,
                card: Card {
                    key: format!("end:{}:{}", m.id, m.end.timestamp()),
                    kind: Kind::Ended,
                    meeting: m.into(),
                    next: Some(next.into()),
                    starts_at: m.start,
                    expires_at: m.end + Duration::minutes(10),
                },
            });
        }
    }
    out
}

/// "Still in it?" is asked only about a meeting the user wrote in.
pub fn fireable<'a>(
    plan: &'a [Due],
    now: DateTime<Utc>,
    fired: &HashSet<String>,
    noted: Option<&str>,
) -> Vec<&'a Due> {
    plan.iter()
        .filter(|d| d.at <= now && now < d.until && !fired.contains(&d.card.key))
        .filter(|d| d.card.kind == Kind::Starting || noted == Some(d.card.meeting.id.as_str()))
        .collect()
}

pub fn next_wake(
    plan: &[Due],
    now: DateTime<Utc>,
    fired: &HashSet<String>,
) -> Option<DateTime<Utc>> {
    plan.iter()
        .filter(|d| d.at > now && !fired.contains(&d.card.key))
        .map(|d| d.at)
        .min()
}

/// A flag plus a timed wait, so a thread sleeps until its moment or until it is poked.
#[derive(Default)]
pub struct Wake {
    dirty: Mutex<bool>,
    cv: Condvar,
}

impl Wake {
    pub fn poke(&self) {
        *self.dirty.lock().unwrap() = true;
        self.cv.notify_all();
    }

    pub fn sleep(&self, wait: std::time::Duration) {
        let mut dirty = self.dirty.lock().unwrap();
        if !*dirty {
            dirty = self.cv.wait_timeout(dirty, wait).unwrap().0;
        }
        *dirty = false;
    }
}

/// Shared between the scheduler thread and the commands that change what it should do.
#[derive(Default)]
pub struct Reminders {
    /// Wakes the reminder scheduler: the calendar or its settings changed.
    pub plan: Wake,
    /// Wakes the calendar sync timer: the interval changed.
    pub sync: Wake,
    fired: Mutex<HashSet<String>>,
    noted: Mutex<Option<(String, DateTime<Utc>)>>,
}

impl Reminders {
    pub fn note(&self, meeting_id: &str) {
        *self.noted.lock().unwrap() = Some((meeting_id.to_string(), Utc::now()));
    }

    /// Marks what it returns as shown, so nothing is shown twice.
    pub fn take_fireable(&self, plan: &[Due], now: DateTime<Utc>) -> Vec<Card> {
        let noted = self
            .noted
            .lock()
            .unwrap()
            .clone()
            .filter(|(_, at)| now - *at < NOTE_MEMORY)
            .map(|(id, _)| id);
        let mut fired = self.fired.lock().unwrap();
        let cards: Vec<Card> = fireable(plan, now, &fired, noted.as_deref())
            .into_iter()
            .map(|d| d.card.clone())
            .collect();
        fired.extend(cards.iter().map(|c| c.key.clone()));
        cards
    }

    pub fn next_wake(&self, plan: &[Due], now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        next_wake(plan, now, &self.fired.lock().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
        chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 14, h, m, s).unwrap()
    }

    fn meeting(id: &str, from: (u32, u32), to: (u32, u32)) -> Meeting {
        Meeting {
            id: id.into(),
            title: id.into(),
            start: at(from.0, from.1, 0),
            end: at(to.0, to.1, 0),
        }
    }

    fn day() -> Vec<Meeting> {
        vec![
            meeting("a", (14, 0), (14, 30)),
            meeting("b", (14, 30), (15, 0)),
            meeting("c", (15, 15), (15, 45)),
        ]
    }

    fn keys(due: Vec<&Due>) -> Vec<String> {
        due.into_iter()
            .map(|d| d.card.key.split(':').take(2).collect::<Vec<_>>().join(":"))
            .collect()
    }

    #[test]
    fn reminds_shortly_before_a_meeting_and_not_after_it_began() {
        let plan = plan(&day(), Duration::minutes(2));
        let none = HashSet::new();
        assert!(fireable(&plan, at(13, 57, 0), &none, None).is_empty());
        assert_eq!(
            keys(fireable(&plan, at(13, 58, 30), &none, None)),
            ["start:a"]
        );
        assert!(fireable(&plan, at(14, 1, 30), &none, None).is_empty());
    }

    #[test]
    fn asks_about_the_next_meeting_only_when_you_wrote_in_the_last_one() {
        let plan = plan(&day(), Duration::minutes(2));
        let none = HashSet::new();
        let end_a = at(14, 30, 20);
        assert_eq!(keys(fireable(&plan, end_a, &none, None)), ["start:b"]);
        let both = fireable(&plan, end_a, &none, Some("a"));
        assert_eq!(keys(both), ["end:a", "start:b"]);
        // The gap before c is within 15 minutes, so b gets the question too; c's end has no follower.
        assert_eq!(
            plan.iter().filter(|d| d.card.kind == Kind::Ended).count(),
            2
        );
        let ask = plan
            .iter()
            .find(|d| d.card.key.starts_with("end:b"))
            .unwrap();
        assert_eq!(ask.card.next.as_ref().unwrap().id, "c");
    }

    #[test]
    fn with_a_gap_the_question_comes_just_before_the_next_meeting() {
        let plan = plan(&day(), Duration::minutes(2));
        let ask = plan
            .iter()
            .find(|d| d.card.key.starts_with("end:b"))
            .unwrap();
        assert_eq!(ask.at, at(15, 14, 30));
    }

    #[test]
    fn nothing_fires_twice_and_the_next_wake_moves_on() {
        let reminders = Reminders::default();
        let plan = plan(&day(), Duration::minutes(2));
        let now = at(13, 58, 30);
        assert_eq!(reminders.take_fireable(&plan, now).len(), 1);
        assert!(reminders.take_fireable(&plan, now).is_empty());
        assert_eq!(reminders.next_wake(&plan, now), Some(at(14, 28, 0)));
    }
}
