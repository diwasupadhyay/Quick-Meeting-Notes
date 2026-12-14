//! The daily TXT file format, and saving into it. The TXT file is the source of truth.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use super::storage_service::{read_optional, write_atomic};

const RULE: &str = "--------------------------------------------------";
const UNASSIGNED: &str = "UNASSIGNED NOTES";
const MEETING: &str = "MEETING: ";
/// Continuation lines are indented, so typed text can never pose as a heading or rule.
const INDENT: &str = "           ";

#[derive(Clone, Debug, PartialEq)]
pub enum Section {
    Unassigned,
    Meeting { title: String, time: String },
}

impl Section {
    fn heading(&self) -> String {
        match self {
            Section::Unassigned => UNASSIGNED.into(),
            Section::Meeting { title, time } => {
                format!("{MEETING}{}\nTime: {}", one_line(title), one_line(time))
            }
        }
    }
}

fn one_line(s: &str) -> String {
    s.split(['\r', '\n'])
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

pub fn file_name(date: &str) -> String {
    format!("{date}-Meeting Notes.txt")
}

/// One note as it appears in the file, or `None` if there is nothing to write.
fn format_block(time: &str, text: &str) -> Option<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let body = text
        .split('\n')
        .collect::<Vec<_>>()
        .join(&format!("\n{INDENT}"));
    Some(format!("[{time}] {body}"))
}

fn lines_of(doc: &str) -> Vec<String> {
    doc.trim_start_matches('\u{feff}')
        .lines()
        .map(str::to_string)
        .collect()
}

/// Line range of a section: from below its heading to the rule or heading that ends it.
fn find_section(lines: &[String], heading: &str) -> Option<(usize, usize)> {
    let head: Vec<&str> = heading.split('\n').collect();
    let start = (0..lines.len()).find(|&i| {
        lines.len() - i >= head.len() && head.iter().zip(&lines[i..]).all(|(a, b)| a == b)
    })?;
    let body = start + head.len();
    let end = (body..lines.len())
        .find(|&i| lines[i] == RULE || lines[i] == UNASSIGNED || lines[i].starts_with(MEETING))
        .unwrap_or(lines.len());
    Some((body, end))
}

/// Position of exactly this note (not a longer one starting the same way), latest first.
fn find_block(lines: &[String], (from, to): (usize, usize), block: &str) -> Option<usize> {
    let want: Vec<&str> = block.split('\n').collect();
    (from..to).rev().find(|&i| {
        to - i >= want.len()
            && want.iter().zip(&lines[i..]).all(|(a, b)| a == b)
            && !lines[..to]
                .get(i + want.len())
                .is_some_and(|l| l.starts_with(INDENT))
    })
}

fn contains(doc: &str, heading: &str, block: &str) -> bool {
    let lines = lines_of(doc);
    find_section(&lines, heading).is_some_and(|range| find_block(&lines, range, block).is_some())
}

/// Returns `doc` with `prev` changed into `block`. No `prev` adds a note; no `block` removes one.
/// A `prev` that was edited by hand is left alone and `block` is added after it.
fn upsert(doc: &str, date: &str, heading: &str, prev: Option<&str>, block: Option<&str>) -> String {
    let mut lines = lines_of(doc);
    if lines.iter().all(|l| l.trim().is_empty()) {
        lines = lines_of(&format!(
            "{RULE}\nQUICK MEETING NOTES\nDate: {date}\n{RULE}"
        ));
    }
    let new_lines: Vec<String> = block.map(lines_of).unwrap_or_default();

    let section = find_section(&lines, heading);
    let old = section
        .zip(prev)
        .and_then(|(range, p)| find_block(&lines, range, p).map(|at| (at, p.split('\n').count())));

    if let Some((at, mut len)) = old {
        let removing = block.is_none();
        if removing && lines.get(at + len).is_some_and(|l| l.is_empty()) {
            len += 1;
        }
        lines.splice(at..at + len, new_lines);
        if removing {
            drop_if_empty(&mut lines, heading);
        }
    } else if block.is_some() {
        if let Some((body, end)) = section {
            let mut at = end;
            while at > body && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            let insert = [vec![String::new()], new_lines, vec![String::new()]].concat();
            lines.splice(at..end, insert);
        } else {
            lines.push(String::new());
            lines.extend(lines_of(heading));
            lines.push(String::new());
            lines.extend(new_lines);
            lines.push(String::new());
            lines.push(RULE.to_string());
        }
    }
    lines.join("\n") + "\n"
}

/// Removes a heading that no longer has any notes under it.
fn drop_if_empty(lines: &mut Vec<String>, heading: &str) {
    let Some((body, end)) = find_section(lines, heading) else {
        return;
    };
    if lines.get(end).is_some_and(|l| l == RULE) && lines[body..end].iter().all(|l| l.is_empty()) {
        let mut start = body - heading.split('\n').count();
        if start > 0 && lines[start - 1].is_empty() {
            start -= 1;
        }
        lines.drain(start..=end);
    }
}

/// What was about to be written, so an interrupted save can be finished at next launch.
#[derive(Serialize, Deserialize)]
struct Journal {
    file: PathBuf,
    date: String,
    heading: String,
    prev: Option<String>,
    block: Option<String>,
}

struct Entry {
    date: String,
    time: String,
    section: Section,
    /// The note exactly as last written to disk.
    written: Option<String>,
}

pub struct NotesStore {
    pub dir: PathBuf,
    journal: PathBuf,
    entries: HashMap<String, Entry>,
}

impl NotesStore {
    pub fn new(dir: PathBuf, journal: PathBuf) -> Self {
        Self {
            dir,
            journal,
            entries: HashMap::new(),
        }
    }

    /// Creates or updates note `id` and returns its time. Date and time are fixed by the first
    /// call. A different `section` moves the note; `None` leaves it where it is.
    pub fn save(
        &mut self,
        id: &str,
        text: &str,
        section: Option<Section>,
        now: NaiveDateTime,
    ) -> io::Result<String> {
        // A journal left by an earlier failed save must land before it is overwritten.
        if !self.entries.contains_key(id) {
            self.recover()?;
        }
        let entry = self.entries.entry(id.to_string()).or_insert_with(|| Entry {
            date: now.format("%Y-%m-%d").to_string(),
            time: now.format("%H:%M:%S").to_string(),
            section: section.clone().unwrap_or(Section::Unassigned),
            written: None,
        });
        let moved_from = section.filter(|s| *s != entry.section).map(|s| {
            (
                std::mem::replace(&mut entry.section, s),
                entry.written.take(),
            )
        });
        let block = format_block(&entry.time, text);
        let time = entry.time.clone();
        if block == entry.written && moved_from.is_none() {
            return Ok(time);
        }
        let journal = Journal {
            file: self.dir.join(file_name(&entry.date)),
            date: entry.date.clone(),
            heading: entry.section.heading(),
            prev: entry.written.clone(),
            block: block.clone(),
        };
        if let Err(e) = commit(&self.journal, &journal) {
            if let Some((section, written)) = moved_from {
                (entry.section, entry.written) = (section, written);
            }
            return Err(e);
        }
        entry.written = block;
        // The old copy goes only after the new one is safely on disk.
        if let Some((section, Some(old))) = moved_from {
            let removal = Journal {
                heading: section.heading(),
                prev: Some(old),
                block: None,
                ..journal
            };
            commit(&self.journal, &removal)?;
        }
        Ok(time)
    }

    /// Finishes a save that was interrupted. Safe to run repeatedly.
    pub fn recover(&self) -> io::Result<()> {
        let Some(raw) = read_optional(&self.journal)? else {
            return Ok(());
        };
        // An unreadable journal can't be replayed; keeping it would block every later note.
        if let Ok(journal) = serde_json::from_str::<Journal>(&raw) {
            let doc = read_optional(&journal.file)?.unwrap_or_default();
            let done = journal
                .block
                .as_deref()
                .is_some_and(|b| contains(&doc, &journal.heading, b));
            if !done {
                apply(&journal)?;
            }
        }
        std::fs::remove_file(&self.journal)
    }
}

fn commit(journal_path: &Path, journal: &Journal) -> io::Result<()> {
    write_atomic(journal_path, &serde_json::to_string(journal)?)?;
    apply(journal)?;
    // A leftover journal is harmless: replaying it finds the note already there.
    let _ = std::fs::remove_file(journal_path);
    Ok(())
}

/// Re-reads the file every time so edits made in other programs are kept.
fn apply(j: &Journal) -> io::Result<()> {
    let old = read_optional(&j.file)?;
    if old.is_none() && j.block.is_none() {
        return Ok(());
    }
    let new = upsert(
        old.as_deref().unwrap_or_default(),
        &j.date,
        &j.heading,
        j.prev.as_deref(),
        j.block.as_deref(),
    );
    write_atomic(&j.file, &new)
}

#[cfg(test)]
mod tests;
