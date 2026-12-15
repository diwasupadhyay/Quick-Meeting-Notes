//! Read-only calendar sync and "which meeting is on now".
//!
//! Only id, title and times are cached. Each sync re-reads a three-day window: Google's sync
//! tokens can't be combined with a time window, and without one, recurring events never end.

use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{DateTime, Duration, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::auth_service::{self, AuthError};
use super::notes_service::Section;
use super::storage_service::{read_optional, write_atomic};

const EVENTS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
const FIELDS: &str = "summary,nextPageToken,items(id,status,summary,eventType,start,end,attendees(self,responseStatus))";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl Meeting {
    pub fn time_range(&self) -> String {
        let local = |t: DateTime<Utc>| t.with_timezone(&Local).format("%-I:%M %p").to_string();
        format!("{} - {}", local(self.start), local(self.end))
    }

    pub fn section(&self) -> Section {
        Section::Meeting {
            title: self.title.clone(),
            time: self.time_range(),
        }
    }
}

/// Keeps real meetings: timed, not cancelled or declined, not focus time or out-of-office.
fn parse_events(items: &[Value]) -> Vec<Meeting> {
    let time = |v: &Value| {
        let parsed = DateTime::parse_from_rfc3339(v["dateTime"].as_str()?).ok()?;
        Some(parsed.with_timezone(&Utc))
    };
    items
        .iter()
        .filter(|e| e["status"] != "cancelled")
        .filter(|e| {
            matches!(
                e["eventType"].as_str(),
                None | Some("default" | "fromGmail")
            )
        })
        .filter(|e| {
            !e["attendees"].as_array().is_some_and(|people| {
                people
                    .iter()
                    .any(|p| p["self"] == true && p["responseStatus"] == "declined")
            })
        })
        .filter_map(|e| {
            Some(Meeting {
                id: e["id"].as_str()?.to_string(),
                title: e["summary"].as_str().unwrap_or("(No title)").to_string(),
                start: time(&e["start"])?,
                end: time(&e["end"])?,
            })
        })
        .collect()
}

fn active(meetings: &[Meeting], now: DateTime<Utc>) -> Vec<&Meeting> {
    meetings
        .iter()
        .filter(|m| m.start <= now && now < m.end)
        .collect()
}

/// Everything on today's date, earliest first: what the user can file a note under by hand.
fn on_day(meetings: &[Meeting], day: chrono::NaiveDate) -> Vec<&Meeting> {
    let mut today: Vec<_> = meetings
        .iter()
        .filter(|m| m.start.with_timezone(&Local).date_naive() == day)
        .collect();
    today.sort_by_key(|m| m.start);
    today
}

/// When the set of active meetings next changes, so the UI can wait instead of polling.
fn next_change(meetings: &[Meeting], now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    meetings
        .iter()
        .flat_map(|m| [m.start, m.end])
        .filter(|t| *t > now)
        .min()
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Cache {
    connected: bool,
    account: Option<String>,
    last_sync: Option<DateTime<Utc>>,
    meetings: Vec<Meeting>,
}

#[derive(Default)]
struct Inner {
    cache: Cache,
    needs_reconnect: bool,
    error: Option<String>,
    /// Bumped on connect/disconnect so a sync already in flight can't undo it.
    generation: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    NotConfigured,
    Disconnected,
    Connected,
    Reconnect,
}

#[derive(Serialize)]
pub struct ActiveMeeting {
    id: String,
    title: String,
    time: String,
    ended: bool,
}

impl From<&Meeting> for ActiveMeeting {
    fn from(m: &Meeting) -> Self {
        Self {
            id: m.id.clone(),
            title: m.title.clone(),
            time: m.time_range(),
            ended: m.end <= Utc::now(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    status: Status,
    account: Option<String>,
    last_sync: Option<DateTime<Utc>>,
    error: Option<String>,
    meetings: Vec<ActiveMeeting>,
    today: Vec<ActiveMeeting>,
    next_change: Option<DateTime<Utc>>,
}

pub struct Calendar {
    path: PathBuf,
    inner: Mutex<Inner>,
    /// One sync at a time.
    syncing: Mutex<()>,
}

impl Calendar {
    pub fn load(path: PathBuf) -> Self {
        let cache = read_optional(&path)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let inner = Inner {
            cache,
            ..Inner::default()
        };
        Self {
            path,
            inner: Mutex::new(inner),
            syncing: Mutex::new(()),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let inner = self.inner.lock().unwrap();
        let cache = &inner.cache;
        let now = Utc::now();
        let status = match (auth_service::is_configured(), cache.connected) {
            (false, _) => Status::NotConfigured,
            (true, false) => Status::Disconnected,
            (true, true) if inner.needs_reconnect => Status::Reconnect,
            (true, true) => Status::Connected,
        };
        Snapshot {
            status,
            account: cache.account.clone(),
            last_sync: cache.last_sync,
            error: inner.error.clone(),
            meetings: active(&cache.meetings, now)
                .into_iter()
                .map(ActiveMeeting::from)
                .collect(),
            today: on_day(&cache.meetings, Local::now().date_naive())
                .into_iter()
                .map(ActiveMeeting::from)
                .collect(),
            next_change: next_change(&cache.meetings, now),
        }
    }

    pub fn meetings(&self) -> Vec<Meeting> {
        self.inner.lock().unwrap().cache.meetings.clone()
    }

    pub fn section_for(&self, meeting_id: &str) -> Option<Section> {
        let inner = self.inner.lock().unwrap();
        inner
            .cache
            .meetings
            .iter()
            .find(|m| m.id == meeting_id)
            .map(Meeting::section)
    }

    /// Covers startup and waking from sleep without watching OS power events.
    pub fn is_stale(&self, minutes: i64) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.cache.connected
            && inner
                .cache
                .last_sync
                .is_none_or(|t| Utc::now() - t >= Duration::minutes(minutes))
    }

    fn save(&self, cache: &Cache) -> Result<(), String> {
        serde_json::to_string(cache)
            .map_err(std::io::Error::from)
            .and_then(|json| write_atomic(&self.path, &json))
            .map_err(|e| format!("Couldn't save the calendar cache: {e}"))
    }

    pub fn connect(&self) -> Result<(), String> {
        let token = auth_service::sign_in()?;
        auth_service::store_token(&token)?;
        {
            let mut inner = self.inner.lock().unwrap();
            let generation = inner.generation + 1;
            let cache = Cache {
                connected: true,
                ..Cache::default()
            };
            *inner = Inner {
                cache,
                generation,
                ..Inner::default()
            };
            self.save(&inner.cache)?;
        }
        self.sync();
        Ok(())
    }

    pub fn disconnect(&self) -> Result<(), String> {
        auth_service::sign_out()?;
        let mut inner = self.inner.lock().unwrap();
        let generation = inner.generation + 1;
        *inner = Inner {
            generation,
            ..Inner::default()
        };
        self.save(&inner.cache)
    }

    /// Never fails: problems are recorded for the UI and the old cache stays usable.
    pub fn sync(&self) {
        let _one_at_a_time = self.syncing.lock().unwrap();
        let generation = {
            let inner = self.inner.lock().unwrap();
            if !inner.cache.connected || !auth_service::is_configured() {
                return;
            }
            inner.generation
        };
        let result = fetch();
        let mut inner = self.inner.lock().unwrap();
        if inner.generation != generation {
            return;
        }
        match result {
            Ok((account, meetings)) => {
                inner.cache.account = account;
                inner.cache.meetings = meetings;
                inner.cache.last_sync = Some(Utc::now());
                inner.needs_reconnect = false;
                inner.error = self.save(&inner.cache).err();
            }
            Err(AuthError::Revoked) => {
                inner.needs_reconnect = true;
                inner.error = Some("Google sign-in expired or was revoked.".into());
            }
            Err(AuthError::Other(message)) => inner.error = Some(message),
        }
    }
}

/// Returns the account (the primary calendar's name) and the meetings around today.
fn fetch() -> Result<(Option<String>, Vec<Meeting>), AuthError> {
    let token = auth_service::stored_token()
        .map_err(AuthError::Other)?
        .ok_or(AuthError::Revoked)?;
    let bearer = format!("Bearer {}", auth_service::access_token(&token)?);
    let agent = auth_service::agent();
    let now = Utc::now();
    let from = (now - Duration::days(1)).to_rfc3339();
    let to = (now + Duration::days(2)).to_rfc3339();
    let offline = |e| AuthError::Other(format!("Couldn't reach Google Calendar: {e}"));

    let mut meetings = Vec::new();
    let mut page = None::<String>;
    loop {
        let mut request = agent
            .get(EVENTS_URL)
            .header("Authorization", &bearer)
            .query("singleEvents", "true")
            .query("maxResults", "250")
            // Only what is used: less to download, and no descriptions or guest lists.
            .query("fields", FIELDS)
            .query("timeMin", &from)
            .query("timeMax", &to);
        if let Some(page) = &page {
            request = request.query("pageToken", page);
        }
        let mut response = request.call().map_err(offline)?;
        let status = response.status();
        let body: Value = response.body_mut().read_json().map_err(offline)?;
        if status.as_u16() == 401 {
            return Err(AuthError::Revoked);
        }
        if !status.is_success() {
            let reason = body["error"]["message"].as_str().unwrap_or("unknown error");
            return Err(AuthError::Other(format!("Google Calendar error: {reason}")));
        }
        meetings.extend(parse_events(
            body["items"].as_array().map_or(&[], Vec::as_slice),
        ));
        page = body["nextPageToken"].as_str().map(str::to_string);
        if page.is_none() {
            return Ok((body["summary"].as_str().map(str::to_string), meetings));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(id: &str, from: &str, to: &str) -> Value {
        json!({"id": id, "summary": id,
               "start": {"dateTime": format!("2026-12-14T{from}:00+05:30")},
               "end": {"dateTime": format!("2026-12-14T{to}:00+05:30")}})
    }

    fn utc(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn keeps_only_meetings_the_user_is_in() {
        let mut declined = event("declined", "10:00", "11:00");
        declined["attendees"] = json!([{"self": true, "responseStatus": "declined"}]);
        let mut cancelled = event("cancelled", "10:00", "11:00");
        cancelled["status"] = json!("cancelled");
        let mut focus = event("focus", "10:00", "11:00");
        focus["eventType"] = json!("focusTime");
        let all_day =
            json!({"id": "wfh", "start": {"date": "2026-12-14"}, "end": {"date": "2026-12-15"}});
        let items = [
            event("real", "10:00", "11:00"),
            declined,
            cancelled,
            focus,
            all_day,
        ];
        let ids: Vec<_> = parse_events(&items).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["real"]);
    }

    #[test]
    fn overlapping_meetings_are_all_offered() {
        let meetings = parse_events(&[event("a", "10:00", "11:00"), event("b", "10:30", "11:30")]);
        let at = |t: &str| utc(&format!("2026-12-14T{t}:00+05:30"));
        let ids = |t: &str| {
            active(&meetings, at(t))
                .iter()
                .map(|m| m.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("10:45"), ["a", "b"]);
        assert_eq!(ids("11:00"), ["b"]);
        assert!(ids("09:59").is_empty());
        let day = |t: &str| at(t).with_timezone(&Local).date_naive();
        let order: Vec<_> = on_day(&meetings, day("10:00"))
            .iter()
            .map(|m| &m.id)
            .collect();
        assert_eq!(order, ["a", "b"]);
        assert_eq!(next_change(&meetings, at("10:45")), Some(at("11:00")));
        assert_eq!(next_change(&meetings, at("12:00")), None);
    }
}
