//! The incidents the field recorder wrote (`docs/field.md`). Only its header, its `incident` lines and the frame report
//! before one are read: never an input line, so nothing a user typed leaves even with `with_full_content`.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::encode::{self, FrameEncoder, Head, JANK, Present};
use crate::window::Names;
use crate::worker::base;

const DETECTORS: [&str; 6] = [
    "steady-redraw",
    "scroll-row-work",
    "remount",
    "over-budget",
    "input-latency",
    "waste",
];
const PHASES: [&str; 11] = [
    "Input", "Effects", "Build", "Layout", "Paint", "Commit", "Compose", "Encode", "Upload", "Gpu", "Present",
];
const OPS: [&str; 20] = [
    "Setup",
    "Body",
    "Unmount",
    "Remount",
    "Binding",
    "Effect",
    "Handler",
    "MailAnswer",
    "TimerRun",
    "LayoutAsk",
    "LayoutRun",
    "Measure",
    "Place",
    "Shape",
    "Record",
    "PropertyMove",
    "Encode",
    "Upload",
    "AccessSend",
    "Other",
];
const CAUSES: [&str; 11] = [
    "Unknown",
    "Signal",
    "Input",
    "Scroll",
    "Resize",
    "Animation",
    "Mail",
    "Timer",
    "Mount",
    "Theme",
    "Engine",
];
/// The version of the rules that judge frames (R4 of `docs/research-2026-12-10-gpui-hang-journal.md`): sent as
/// `rules_version` in every window log and `perf` incident, so a series in a dashboard never mixes two definitions
/// of a detector (GPUI's `MEASUREMENT_VERSION`, hwui's legacy jank kept apart). Bump it when any of them changes: a
/// detector's rule or floor in `gui::profile::detect` (the record's `detectors` bits), the `jank` classes, or this
/// crate's own [`crate::volume::LONG_TASK`], [`crate::volume::LATENCY_BUDGET_US`] and the perf incident rules here
/// (signature, one per signature a minute, the gesture rule). Logs without it were judged before versioning.
///
/// History: 1, the rules as first versioned; 2, TIMER-SPAN (issue 926) changed a detector rule; 3, a frame's UI
/// time (`phases_us.ui`, the RUM long task) is the outer phases only, as gui judges it (issue 928, D389): before 3,
/// effects and bindings were counted twice; 4, a perf signature hashes the top site's path of kinds (a body's type
/// and label) instead of its display names, so bodies that share a short name sign apart (issue 118, D392).
pub(crate) const RULES_VERSION: u64 = 4;
const HISTORY: usize = 8;
const INCIDENT_BYTES: usize = 32 * 1024;
const MINUTE_NS: u64 = 60_000_000_000;

#[derive(Default)]
pub(crate) struct Perf {
    frames: VecDeque<(Head, Vec<u8>)>,
    encoder: FrameEncoder,
    signatures: HashSet<(u64, u64)>,
    minute: u64,
}

pub(crate) struct PerfIncident {
    pub(crate) log: Map<String, Value>,
    pub(crate) detector: &'static str,
    pub(crate) signature: String,
}

impl PerfIncident {
    pub(crate) fn rum(&self) -> (u64, &'static str, Value) {
        let field = |name| self.log.get(name).cloned().unwrap_or_default();
        let mut context = json!({
            "frame": field("frame"), "window": field("window"), "detector": self.detector, "signature": self.signature,
        });
        if let Some(context) = context.as_object_mut() {
            for key in ["present_seq", "input_seq"] {
                if let Some(value) = self.log.get(key) {
                    context.insert(key.to_owned(), value.clone());
                }
            }
        }
        (field("t0_ns").as_u64().unwrap_or_default(), self.detector, context)
    }
}

impl Perf {
    fn record(&mut self, at: u64, signature: u64) -> bool {
        let minute = at.saturating_div(MINUTE_NS);
        if self.minute < minute {
            self.minute = minute;
            let before = minute.saturating_sub(1);
            self.signatures.retain(|(minute, _)| *minute >= before);
        }
        minute >= self.minute.saturating_sub(1) && self.signatures.insert((minute, signature))
    }

    pub(crate) fn gesture(
        &mut self,
        window: u16,
        page: String,
        at: u64,
        gesture: &gui::observe::ScrollGesture,
        present: Option<&Present>,
    ) -> Option<PerfIncident> {
        let detector = "input-latency";
        let signature = signature(detector, 0, 3); // Scroll has no UI attribution site: no kinds.
        if !self.record(at, signature) {
            return None;
        }
        let signature = format!("{signature:016x}");
        // Keep the join keys when the present's whole membership exceeds the incident share.
        let blob = present
            .filter(|present| present.wire_len() <= INCIDENT_BYTES)
            .map(|present| self.encoder.frames_blob(&[], window, &[present]))
            .filter(|blob| blob.len() <= INCIDENT_BYTES)
            .unwrap_or_else(|| self.encoder.frames_blob(&[], window, &[]));
        let mut log = base("incident", detector);
        log.extend(Map::from_iter([
            ("incident.kind".to_owned(), "perf".into()),
            ("incident.detector".to_owned(), detector.into()),
            ("incident.signature".to_owned(), signature.clone().into()),
            ("status".to_owned(), "warn".into()),
            ("rules_version".to_owned(), RULES_VERSION.into()),
            ("page".to_owned(), page.into()),
            ("window".to_owned(), window.into()),
            ("t0_ns".to_owned(), at.into()),
            ("input_seq".to_owned(), gesture.first_input_seq.into()),
            ("top".to_owned(), json!([])),
            (
                "latency_ms".to_owned(),
                crate::rum::millis_from_micros(gesture.latency_p95_us).into(),
            ),
            ("blob".to_owned(), blob.into()),
        ]));
        if let Some(present) = present {
            log.insert("present_seq".to_owned(), present.sequence().into());
        }
        Some(PerfIncident {
            log,
            detector,
            signature,
        })
    }

    /// Observe a finished frame. Keep the history across reporting-window boundaries.
    pub(crate) fn frame(&mut self, head: Head, block: &[u8], names: &Names) -> Option<PerfIncident> {
        let capture = if head.detectors == 0 {
            None
        } else {
            self.capture(head, block, names)
        };
        let mut bytes = if self.frames.len() == HISTORY.saturating_sub(1) {
            self.frames.pop_front().map_or_else(Vec::new, |(_, mut bytes)| {
                bytes.clear();
                bytes
            })
        } else {
            Vec::new()
        };
        bytes.extend_from_slice(block);
        self.frames.push_back((head, bytes));
        capture
    }

    fn capture(&mut self, head: Head, block: &[u8], names: &Names) -> Option<PerfIncident> {
        let mut costs: Vec<_> = encode::costs(block).collect();
        costs.sort_by_key(|cost| std::cmp::Reverse(cost.self_ns));
        // The top site's path of kinds (D392): two bodies with one display name sign apart, a line shift does not.
        let top_site = costs.first().map_or(0, |cost| names.kind_path(cost.site));
        let cause = costs.first().map_or(0, |cost| cost.why >> 28);
        let (bit, detector, signature) = DETECTORS.iter().enumerate().find_map(|(index, detector)| {
            let bit = 1u32.checked_shl(u32::try_from(index).ok()?)?;
            if head.detectors & bit == 0 {
                return None;
            }
            let signature = signature(detector, top_site, cause);
            self.record(head.t0_ns, signature)
                .then_some((bit, *detector, format!("{signature:016x}")))
        })?;
        let top: Vec<_> = costs
            .iter()
            .take(10)
            .map(|cost| {
                json!({
                    "site": names.path(cost.site),
                    "why": cause_name(cost.why, names),
                    "phase": PHASES.get(usize::from(cost.phase)).unwrap_or(&"Unknown"),
                    "op": OPS.get(usize::from(cost.op)).unwrap_or(&"Other"),
                    "count": cost.count, "unchanged": cost.unchanged, "self_ns": cost.self_ns,
                })
            })
            .collect();
        let first = self
            .frames
            .iter()
            .position(|(past, _)| past.detectors & bit != 0)
            .unwrap_or(self.frames.len())
            .saturating_sub(2);
        let mut blocks: Vec<&[u8]> = self
            .frames
            .iter()
            .skip(first)
            .map(|(_, bytes)| bytes.as_slice())
            .chain([block])
            .collect();
        // Trimmed by the size of the blob as sent, never the raw blocks (issue 903): v3 columns compress alike frames
        // many times over. Each retry keeps the newest frames the last size suggests fit, at least one fewer.
        let mut blob = self.encoder.frames_blob(&blocks, head.window, &[]);
        while blocks.len() > 1 && blob.len() > INCIDENT_BYTES {
            let keep = blocks
                .len()
                .saturating_mul(INCIDENT_BYTES)
                .checked_div(blob.len())
                .unwrap_or(1)
                .clamp(1, blocks.len().saturating_sub(1));
            blocks.drain(..blocks.len().saturating_sub(keep));
            blob = self.encoder.frames_blob(&blocks, head.window, &[]);
        }
        let mut log = base("incident", detector);
        log.extend(Map::from_iter([
            ("incident.kind".to_owned(), "perf".into()),
            ("incident.detector".to_owned(), detector.into()),
            ("incident.signature".to_owned(), signature.clone().into()),
            ("status".to_owned(), "warn".into()),
            ("rules_version".to_owned(), RULES_VERSION.into()),
            ("page".to_owned(), names.page(head.page).into()),
            ("frame".to_owned(), head.frame.into()),
            ("window".to_owned(), head.window.into()),
            ("t0_ns".to_owned(), head.t0_ns.into()),
            ("top".to_owned(), Value::Array(top)),
            (
                "jank".to_owned(),
                JANK.get(usize::from(head.jank)).copied().unwrap_or_default().into(),
            ),
            (
                "latency_ms".to_owned(),
                (f64::from(head.input_to_shown_us) / 1_000.0).into(),
            ),
            ("blob".to_owned(), blob.into()),
        ]));
        Some(PerfIncident {
            log,
            detector,
            signature,
        })
    }
}

fn signature(detector: &str, kinds: u64, cause: u32) -> u64 {
    // FNV-1a over the detector, the top site's path of kinds and the cause kind, stable across installs, interner
    // assignment and line shifts (D392).
    detector
        .bytes()
        .chain([0])
        .chain(kinds.to_le_bytes())
        .chain(cause.to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
}

fn cause_name(why: u32, names: &Names) -> String {
    let id = why & 0x0fff_ffff;
    match CAUSES
        .get(usize::try_from(why >> 28).unwrap_or_default())
        .copied()
        .unwrap_or("Unknown")
    {
        "Signal" => format!("Signal({})", names.signal(id)),
        "Input" => {
            let kind = ["pointer", "key", "text", "wheel", "drag", "hover", "touch", "other"]
                .get(usize::try_from(id >> 24).unwrap_or_default())
                .unwrap_or(&"other");
            format!("Input({kind}#{})", id & 0x00ff_ffff)
        }
        kind @ ("Scroll" | "Animation" | "Mail" | "Timer" | "Mount") => format!("{kind}({})", names.path(id)),
        "Resize" => format!("Resize(window {id})"),
        "Engine" => format!(
            "Engine({})",
            ["none", "evicted", "device-lost", "fonts", "other"]
                .get(usize::try_from(id).unwrap_or_default())
                .unwrap_or(&"other")
        ),
        kind => kind.to_owned(),
    }
}

/// The lines already spooled (the spool sends them), so a restart sends none twice.
const SENT_FILE: &str = "telemetry-sent.tsv";

/// Held by the one process that sends a folder's reports. Apps that share a name share the folder, and every one of
/// them would otherwise send every report.
const SENDER_LOCK: &str = "telemetry-sender.lock";

pub(crate) struct Incidents {
    directory: PathBuf,
    /// The folder's sender lock while this process holds it, for the rest of its run.
    sender: Option<crate::spool::Lock>,
    /// Read from [`SENT_FILE`] when this process becomes the sender: the ledger has one writer, the sender.
    sent: BTreeSet<String>,
    queued: HashSet<String>,
    /// The length each report had when last read.
    read: HashMap<String, u64>,
}

impl Incidents {
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            sender: None,
            sent: BTreeSet::new(),
            queued: HashSet::new(),
            read: HashMap::new(),
        }
    }

    /// Whether this process sends the folder's reports: it holds the sender lock, or takes it now that no one does,
    /// and then reads what the senders before it recorded.
    fn sending(&mut self) -> bool {
        if self.sender.is_some() {
            return true;
        }
        let Some(lock) = crate::spool::lock_file(&self.directory.join(SENDER_LOCK)) else {
            return false;
        };
        self.sent = fs::read_to_string(self.directory.join(SENT_FILE))
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        self.sender = Some(lock);
        true
    }

    /// The reports folder this reads.
    pub(crate) fn directory(&self) -> &std::path::Path {
        &self.directory
    }

    /// One log for each incident line not yet sent or queued, with the key it is remembered by.
    pub(crate) fn collect(&mut self) -> Vec<(String, Map<String, Value>)> {
        let mut found = Vec::new();
        if !self.sending() {
            return found;
        }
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

    /// Best effort: a lost write only repeats logs after a restart.
    pub(crate) fn save(&self) {
        if self.sender.is_none() {
            return;
        }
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

    /// Issue 903 (2): an incident keeps every frame of its history that its v3 blob has room for. Eight frames of
    /// 256 alike attribution entries (the most a record holds) are 61 KB raw but a few KB encoded, so all eight go;
    /// trimming them by raw size kept four.
    #[test]
    fn an_incident_keeps_every_history_frame_its_blob_has_room_for() {
        let mut perf = Perf::default();
        let names = Names::default();
        let mut captured = None;
        for i in 0..8u64 {
            // Every frame trips steady-redraw; the last opens a new minute, so it is captured again with history.
            let t0 = if i == 7 { MINUTE_NS.saturating_add(1) } else { i };
            let mut block = crate::testkit::block(t0, 1, 0, 256, 7);
            block[8..16].copy_from_slice(&i.to_le_bytes());
            block[256..260].copy_from_slice(&1u32.to_le_bytes());
            let head = Head::read(&block).unwrap();
            if let Some(incident) = perf.frame(head, &block, &names) {
                captured = Some(incident);
            }
        }
        let incident = captured.unwrap();
        assert_eq!(incident.log["t0_ns"], MINUTE_NS.saturating_add(1));
        let blob = incident.log["blob"].as_str().unwrap();
        assert!(blob.len() <= INCIDENT_BYTES);
        let decoded = crate::testkit::decode_blobs(&[blob]).unwrap();
        assert_eq!(decoded[0][0].as_array().unwrap().len(), 8, "every frame fits encoded");
    }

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

    /// Several apps that share a name (cove, cove Dev A, cove Dev B) share one reports folder. Each process read
    /// every report and kept what it had sent to itself, so a report went out once per running process (Datadog:
    /// one report's abort and hang three times each, from three sessions alive at once). One process sends a
    /// folder's reports; the next takes over when it ends, from what the ledger says was sent.
    #[test]
    fn processes_sharing_a_folder_send_each_report_once() {
        let dir = crate::testkit::folder("incidents-one-sender");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("gui-field-1.log"),
            "gui 0.2.1 -\n3.0 incident hang 00ab frame 3 site frame\n",
        )
        .unwrap();
        let mut first = Incidents::new(dir.clone());
        let mut second = Incidents::new(dir.clone());
        let taken = first.collect();
        assert_eq!(taken.len(), 1);
        assert!(
            second.collect().is_empty(),
            "a second process sends nothing while the first sends"
        );

        // The sender ends before it records the incident as sent (a crash after spooling, or before): nothing is
        // lost, the next sender sends it.
        drop(first);
        assert_eq!(
            second.collect().len(),
            1,
            "the next sender sends what the last left unrecorded"
        );
        for (key, _) in taken {
            second.sent(key);
        }
        second.save();
        drop(second);

        let mut third = Incidents::new(dir);
        assert!(
            third.collect().is_empty(),
            "a sender that takes over sends nothing already recorded"
        );
    }
}
