use super::*;
use chrono::NaiveDate;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("qmn-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    fn store(&self) -> NotesStore {
        NotesStore::new(self.0.join("notes"), self.0.join("journal.json"))
    }
    fn read(&self, date: &str) -> String {
        fs::read_to_string(self.0.join("notes").join(file_name(date))).unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn at(day: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, day)
        .unwrap()
        .and_hms_opt(h, m, s)
        .unwrap()
}

fn meeting(title: &str, time: &str) -> Section {
    Section::Meeting {
        title: title.into(),
        time: time.into(),
    }
}

fn loose(s: &mut NotesStore, id: &str, text: &str, now: NaiveDateTime) {
    s.save(id, text, None, now).unwrap();
}

#[test]
fn creates_daily_file_with_header_and_timestamp() {
    let t = Temp::new();
    loose(&mut t.store(), "a", "first", at(14, 14, 22, 5));
    assert_eq!(file_name("2026-12-14"), "2026-12-14-Meeting Notes.txt");
    assert_eq!(
        t.read("2026-12-14"),
        format!("{RULE}\nQUICK MEETING NOTES\nDate: 2026-12-14\n{RULE}\n\nUNASSIGNED NOTES\n\n[14:22:05] first\n\n{RULE}\n")
    );
}

#[test]
fn typing_updates_one_note_in_place() {
    let t = Temp::new();
    let mut s = t.store();
    for (i, text) in ["h", "hel", "hello", "hello"].iter().enumerate() {
        loose(&mut s, "a", text, at(14, 9, 0, i as u32));
    }
    let doc = t.read("2026-12-14");
    assert!(doc.contains("[09:00:00] hello\n"));
    assert_eq!(doc.matches("[09:00").count(), 1);
}

#[test]
fn reuses_meeting_sections_and_keeps_order() {
    let t = Temp::new();
    let mut s = t.store();
    let weekly = meeting("Weekly", "10:00 AM - 10:30 AM");
    let client = meeting("Client", "11:00 AM - 11:45 AM");
    s.save("a", "one", Some(weekly.clone()), at(14, 10, 4, 0))
        .unwrap();
    s.save("b", "two", Some(client), at(14, 11, 3, 0)).unwrap();
    s.save("c", "three", Some(weekly), at(14, 11, 5, 0))
        .unwrap();
    loose(&mut s, "d", "loose", at(14, 12, 0, 0));
    let doc = t.read("2026-12-14");
    assert_eq!(
        doc.matches("MEETING: Weekly\nTime: 10:00 AM - 10:30 AM")
            .count(),
        1
    );
    let order: Vec<_> = ["one", "three", "Client", "two", "UNASSIGNED", "loose"]
        .iter()
        .map(|w| doc.find(w).unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{doc}");
}

#[test]
fn same_title_at_another_time_is_another_section() {
    let t = Temp::new();
    let mut s = t.store();
    s.save(
        "a",
        "am",
        Some(meeting("Sync", "9:00 AM - 9:15 AM")),
        at(14, 9, 1, 0),
    )
    .unwrap();
    s.save(
        "b",
        "pm",
        Some(meeting("Sync", "4:00 PM - 4:15 PM")),
        at(14, 16, 1, 0),
    )
    .unwrap();
    assert_eq!(t.read("2026-12-14").matches("MEETING: Sync").count(), 2);
}

#[test]
fn typed_text_cannot_forge_structure() {
    let t = Temp::new();
    let mut s = t.store();
    let nasty = format!("a\n{RULE}\nUNASSIGNED NOTES\nMEETING: x");
    loose(&mut s, "a", &nasty, at(14, 9, 0, 0));
    loose(&mut s, "b", "after", at(14, 9, 0, 1));
    let doc = t.read("2026-12-14");
    assert!(
        doc.find("MEETING: x").unwrap() < doc.find("after").unwrap(),
        "{doc}"
    );
    assert_eq!(doc.lines().filter(|l| *l == UNASSIGNED).count(), 1);
}

#[test]
fn hand_edits_are_never_overwritten() {
    let t = Temp::new();
    let mut s = t.store();
    loose(&mut s, "a", "draft", at(14, 9, 0, 0));
    let path = s.dir.join(file_name("2026-12-14"));
    let edited = t
        .read("2026-12-14")
        .replace("draft", "draft, edited by hand")
        .replace('\n', "\r\n");
    fs::write(&path, edited + "my own line\r\n").unwrap();
    loose(&mut s, "a", "draft more", at(14, 9, 0, 5));
    let doc = t.read("2026-12-14");
    for kept in [
        "draft, edited by hand",
        "my own line",
        "[09:00:00] draft more",
    ] {
        assert!(doc.contains(kept), "{doc}");
    }
}

#[test]
fn clearing_a_note_removes_only_that_note() {
    let t = Temp::new();
    let mut s = t.store();
    loose(&mut s, "a", "keep", at(14, 9, 0, 0));
    loose(&mut s, "b", "gone", at(14, 9, 0, 1));
    loose(&mut s, "b", "  ", at(14, 9, 0, 2));
    let doc = t.read("2026-12-14");
    assert!(doc.contains("keep") && !doc.contains("gone"), "{doc}");
}

#[test]
fn a_note_keeps_its_day_across_midnight() {
    let t = Temp::new();
    let mut s = t.store();
    loose(&mut s, "a", "late", at(14, 23, 59, 59));
    loose(&mut s, "a", "late, finished", at(15, 0, 0, 3));
    loose(&mut s, "b", "early", at(15, 0, 0, 4));
    assert!(t.read("2026-12-14").contains("late, finished"));
    let next = t.read("2026-12-15");
    assert!(next.contains("early") && !next.contains("late"));
}

#[test]
fn unreadable_file_is_left_untouched() {
    let t = Temp::new();
    let mut s = t.store();
    let path = s.dir.join(file_name("2026-12-14"));
    fs::create_dir_all(&s.dir).unwrap();
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(s.save("a", "x", None, at(14, 9, 0, 0)).is_err());
    assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);
}

#[test]
fn recovery_finishes_an_interrupted_save_once() {
    let t = Temp::new();
    loose(&mut t.store(), "a", "partial", at(14, 9, 0, 0));
    // Simulate dying after the journal was written but before the TXT file was.
    let journal = Journal {
        file: t.0.join("notes").join(file_name("2026-12-14")),
        date: "2026-12-14".into(),
        heading: UNASSIGNED.into(),
        prev: Some("[09:00:00] partial".into()),
        block: Some("[09:00:00] partial and complete".into()),
    };
    let raw = serde_json::to_string(&journal).unwrap();
    for _ in 0..2 {
        // The second pass simulates dying after the TXT write but before journal removal.
        fs::write(t.0.join("journal.json"), &raw).unwrap();
        t.store().recover().unwrap();
        assert!(!t.0.join("journal.json").exists());
        let doc = t.read("2026-12-14");
        assert_eq!(doc.matches("[09:00:00]").count(), 1, "{doc}");
        assert!(doc.contains("partial and complete"));
    }
}

#[test]
fn a_failed_write_is_not_lost_when_the_next_note_is_saved() {
    let t = Temp::new();
    let mut s = t.store();
    // A file where the notes folder should be makes the TXT write fail.
    fs::write(&s.dir, "in the way").unwrap();
    assert!(s.save("a", "offline", None, at(14, 9, 0, 0)).is_err());
    fs::remove_file(&s.dir).unwrap();
    loose(&mut t.store(), "b", "later", at(14, 9, 1, 0));
    let doc = t.read("2026-12-14");
    assert!(
        doc.contains("[09:00:00] offline") && doc.contains("[09:01:00] later"),
        "{doc}"
    );
}

#[test]
fn picking_a_meeting_moves_the_note() {
    let t = Temp::new();
    let mut s = t.store();
    loose(&mut s, "a", "hello", at(14, 10, 0, 0));
    let weekly = meeting("Weekly", "10:00 AM - 10:30 AM");
    s.save("a", "hello", Some(weekly), at(14, 10, 0, 5))
        .unwrap();
    s.save("a", "hello there", None, at(14, 10, 0, 9)).unwrap();
    let doc = t.read("2026-12-14");
    assert_eq!(doc.matches("[10:00:00]").count(), 1, "{doc}");
    assert!(
        doc.contains("MEETING: Weekly") && doc.contains("hello there"),
        "{doc}"
    );
    assert!(!doc.contains(UNASSIGNED), "empty section should go: {doc}");
}
