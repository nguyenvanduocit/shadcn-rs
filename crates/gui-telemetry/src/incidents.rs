//! The incidents the field recorder wrote (`docs/field.md`). Only its header, its `incident` lines and the frame report
//! before one are read: never an input line, so nothing a user typed leaves even with `with_full_content`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::worker::base;

/// The lines already sent, so a restart sends none twice.
const SENT_FILE: &str = "telemetry-sent.tsv";

pub(crate) struct Incidents {
    directory: PathBuf,
    sent: BTreeSet<String>,
    queued: HashSet<String>,
    /// The length each report had when last read.
    read: HashMap<String, u64>,
}

impl Incidents {
    pub(crate) fn new(directory: PathBuf) -> Self {
        let sent = fs::read_to_string(directory.join(SENT_FILE))
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        Self {
            directory,
            sent,
            queued: HashSet::new(),
            read: HashMap::new(),
        }
    }

    /// One log for each incident line not yet sent or queued, with the key it is remembered by.
    pub(crate) fn collect(&mut self) -> Vec<(String, Map<String, Value>)> {
        let mut found = Vec::new();
        let Ok(entries) = fs::read_dir(&self.directory) else {
            return found;
        };
        let mut present = HashSet::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let report = path.extension().is_some_and(|e| e == "log" || e == "active");
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !report || !stem.starts_with("gui-field-") {
                continue;
            }
            present.insert(stem.to_owned());
            let Ok(length) = entry.metadata().map(|m| m.len()) else {
                continue;
            };
            if self.read.get(stem) == Some(&length) {
                continue;
            }
            // A report another process holds locked (Windows) is read once sealed.
            let Ok(bytes) = fs::read(&path) else { continue };
            self.read.insert(stem.to_owned(), length);
            for (key, log) in parse(stem, &String::from_utf8_lossy(&bytes)) {
                if !self.sent.contains(&key) && self.queued.insert(key.clone()) {
                    found.push((key, log));
                }
            }
        }
        // The recorder prunes old reports; forget theirs. A report between its two names is listed under one of them.
        if !present.is_empty() {
            self.sent
                .retain(|key| key.split('\t').next().is_some_and(|stem| present.contains(stem)));
        }
        found
    }

    pub(crate) fn sent(&mut self, key: String) {
        self.queued.remove(&key);
        self.sent.insert(key);
    }

    /// A queued log was given up on: it is offered again after a restart.
    pub(crate) fn forget(&mut self, key: &str) {
        self.queued.remove(key);
    }

    /// Best effort: a lost write only repeats logs after a restart.
    pub(crate) fn save(&self) {
        let text: String = self.sent.iter().map(|key| format!("{key}\n")).collect();
        let pending = self.directory.join("telemetry-sent.pending");
        if fs::write(&pending, text).is_ok() {
            drop(fs::rename(pending, self.directory.join(SENT_FILE)));
        }
    }
}

/// The `incident` and `incident-count` lines of one report (`<ms> <word> …`).
fn parse(stem: &str, report: &str) -> Vec<(String, Map<String, Value>)> {
    let mut header = Map::new();
    let mut last_frame = None;
    let mut found = Vec::new();
    // A line still being written has no newline yet.
    let complete = report.rfind('\n').and_then(|end| report.get(..end)).unwrap_or_default();
    for line in complete.lines() {
        let mut words = line.split(' ');
        let (Some(first), second) = (words.next(), words.next()) else {
            continue;
        };
        if matches!(first, "build" | "gui" | "profile" | "env" | "content")
            && let Some((name, rest)) = line.split_once(' ')
        {
            header.insert(format!("recording.{name}"), rest.trim().into());
            continue;
        }
        match second {
            Some("report") => last_frame = Some(line),
            Some(word @ ("incident" | "incident-count")) => {
                let Some((at, rest)) = line.split_once(' ') else {
                    continue;
                };
                let mut log = base("incident", rest);
                log.extend(header.clone());
                log.insert("report".to_owned(), stem.into());
                log.insert("at_ms".to_owned(), at.parse::<f64>().ok().into());
                if word == "incident" {
                    let kind = words.next().unwrap_or_default();
                    log.insert("incident.kind".to_owned(), kind.into());
                    log.insert("incident.signature".to_owned(), words.next().into());
                    if matches!(kind, "panic" | "abort" | "hang") {
                        log.insert("status".to_owned(), "error".into());
                    } else {
                        log.insert("status".to_owned(), "warn".into());
                    }
                    log.insert("last_frame".to_owned(), last_frame.into());
                } else {
                    log.insert("incident.signature".to_owned(), words.next().into());
                    log.insert(
                        "incident.repeats".to_owned(),
                        words.next().and_then(|n| n.parse::<u64>().ok()).into(),
                    );
                }
                found.push((format!("{stem}\t{rest}"), log));
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_incidents_leave_a_report() {
        let report = "gui 0.2.1 -\nprofile release\n1.0 key \"secret\"\n2.0 report frame 3 x\n\
                      3.0 incident panic 00ab frame 3 site Click phase idle location \"a.rs:1\"\n\
                      0 incident-count 00ab 4\n4.0 incident hang 00cd frame";
        let found = parse("gui-field-1", report);
        assert_eq!(found.len(), 2, "the unfinished line waits");
        let text = format!("{found:?}");
        assert!(!text.contains("secret"), "{text}");
        let (_, first) = found.first().unwrap();
        assert_eq!(first.get("incident.kind"), Some(&Value::from("panic")));
        assert_eq!(first.get("status"), Some(&Value::from("error")));
        assert_eq!(first.get("recording.gui"), Some(&Value::from("0.2.1 -")));
    }
}
