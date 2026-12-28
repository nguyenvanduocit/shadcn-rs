//! The profile collector (ADR-0051 §4, §6, §7): the worker's thread drains the engine's record pool when the UI side
//! wakes it (at most 4 times a second while frames flow, never while idle: D300), folds every frame into the window
//! it falls in, and at a window's end has its `window` log and its `frames` logs to spool.
//!
//! A window is a fixed 10 s of session-monotonic time aligned to the session start: `window_index` is the frame's
//! `t0_ns` over 10 s, a plain `u64`. A window closes when a frame of a later one arrives, or when the UI side goes
//! away: windows are sent while frames flow, never while idle.
//!
//! Every UI frame travels (D310): its record and attribution block go in the window's `frames` logs, after the window
//! log, as long as the window's share of the active minute holds ([`crate::volume`]). Past it the frames go in order
//! of interest: a detector bit, then jank (a missed vblank or a jank class), then input to shown over budget, then
//! one baseline frame a second, then the rest; what does not fit is counted as `frames_unsent`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gui::profile::{Feed, NameDelta, PageLabel, SignalName, SiteName, WindowProfile};
use serde_json::{Map, Value, json};

use crate::encode::{self, FrameEncoder, Head, JANK, Present, UI_FIELDS};
use crate::incidents::{Perf, PerfIncident};
use crate::rum::Rum;
use crate::volume::{
    FRAMES_LOG_TARGET, LATENCY_BUDGET_US, LOG_CEILING, LONG_TASK, MAX_HELD_BYTES, NAME_BYTES, PROFILE_SHARE, WINDOW_NS,
    window_bytes,
};
use crate::worker::join::Frames;
use crate::worker::{Counters, base};

/// Values kept per page and field for the spreads; past them a window's spreads are of its first frames.
const SPREAD_VALUES: usize = 8192;
/// The page id that names no page, and the one of `<other>` (§4.4).
const PAGE_NONE: u16 = 0;
const PAGE_OTHER: u16 = 0xFFFF;
/// Site 0 is the root (§4.4).
const ROOT_SITE: u32 = 0;
/// JSON for `,"names":` and `,"names_cut":` plus a 20-digit cut count.
const NAME_KEYS_BYTES: usize = 42;
const TRIAL_RECORDS: usize = 1200;
/// Below this much of the share left, names wait for the next window's rather than open a log for a few.
const MIN_NAMES_ROOM: usize = 1_024;

/// How interesting a frame is, most first: the order frames are kept in when the volume share runs out (D310).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Detector,
    Jank,
    Latency,
    Baseline,
    Rest,
}

/// A frame held for the window's `frames` logs: its rank and time, and where its block is in [`Open::held`].
struct Kept {
    rank: Rank,
    t0_ns: u64,
    start: usize,
    end: usize,
}

/// The spreads' fields: the UI times, then `ui`, `render`, `gpu`, `shown`.
const SPREADS: usize = 14;

#[derive(Default)]
struct PageStats {
    frames: u64,
    values: Vec<[u32; SPREADS]>,
    latency_us: Vec<u32>,
    jank: [u64; 6],
    missed: u64,
    ops: u64,
    unchanged: u64,
    self_ns: u64,
    waste_ns: u64,
}

fn micros(ns: u64) -> u32 {
    u32::try_from(ns.checked_div(1000).unwrap_or(0)).unwrap_or(u32::MAX)
}

impl PageStats {
    fn add(&mut self, head: &Head, block: &[u8]) {
        self.frames = self.frames.saturating_add(1);
        if self.values.len() < SPREAD_VALUES {
            let mut row = [0u32; SPREADS];
            let times = head.ui.iter().map(|t| micros(u64::from(*t)));
            let rest = [
                micros(head.ui_work_ns),
                micros(u64::from(head.render_ns)),
                micros(u64::from(head.gpu_ns)),
                micros(u64::from(head.shown_ns)),
            ];
            for (slot, v) in row.iter_mut().zip(times.chain(rest)) {
                *slot = v;
            }
            self.values.push(row);
            if head.inputs > 0 {
                self.latency_us.push(head.input_to_shown_us);
            }
        }
        if let Some(n) = self.jank.get_mut(usize::from(head.jank)) {
            *n = n.saturating_add(1);
        }
        self.missed = self.missed.saturating_add(u64::from(head.missed_vblanks));
        for c in encode::costs(block).filter(|c| c.timed) {
            self.ops = self.ops.saturating_add(c.count);
            self.unchanged = self.unchanged.saturating_add(c.unchanged);
            self.self_ns = self.self_ns.saturating_add(c.self_ns);
            let waste = c.self_ns.saturating_mul(c.unchanged).checked_div(c.count).unwrap_or(0);
            self.waste_ns = self.waste_ns.saturating_add(waste);
        }
    }

    fn json(&self) -> Value {
        let spread = |values: &mut Vec<u32>| {
            values.sort_unstable();
            json!({
                "p50": encode::percentile(values, 50),
                "p95": encode::percentile(values, 95),
                "max": values.last().copied().unwrap_or(0),
            })
        };
        let mut phases = Map::new();
        let names = UI_FIELDS.iter().copied().chain(["ui", "render", "gpu", "shown"]);
        for (i, name) in names.enumerate() {
            let mut column: Vec<u32> = self.values.iter().filter_map(|row| row.get(i).copied()).collect();
            phases.insert(name.to_owned(), spread(&mut column));
        }
        if !self.latency_us.is_empty() {
            let mut latency = self.latency_us.clone();
            phases.insert("input_to_shown".to_owned(), spread(&mut latency));
        }
        let jank: Map<String, Value> = JANK
            .iter()
            .zip(self.jank)
            .skip(1)
            .map(|(name, n)| ((*name).to_owned(), Value::from(n)))
            .collect();
        json!({
            "frames": self.frames,
            "phases_us": phases,
            "jank": jank,
            "missed_vblanks": self.missed,
            "waste": {
                "ops": self.ops,
                "unchanged": self.unchanged,
                "self_ns": self.self_ns,
                "waste_ns": self.waste_ns,
            },
        })
    }
}

/// A name definition: the table it is in, and its id there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Def {
    Page(u16),
    Site(u32),
    Signal(u32),
}

impl Def {
    /// The definitions `log`'s names delta carries: a window log's, or a `frames` log's that spills names.
    pub(crate) fn carried(log: &Map<String, Value>) -> Vec<Self> {
        let Some(names) = log.get("names") else {
            return Vec::new();
        };
        let ids = |key: &str| {
            names
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.get(0)?.as_u64())
        };
        let pages = ids("pages").filter_map(|id| u16::try_from(id).ok()).map(Self::Page);
        let sites = ids("sites").filter_map(|id| u32::try_from(id).ok()).map(Self::Site);
        let signals = ids("names").filter_map(|id| u32::try_from(id).ok()).map(Self::Signal);
        pages.chain(sites).chain(signals).collect()
    }
}

/// What of a session's name definitions reached the spool (issue 901, as WebRender's interner keeps the map it
/// reconciles a lagging store from: `docs/research-2026-12-12-telemetry-data-loss.md`). A definition is offered by
/// one window at a time: the spool's admission counts it, a decline or a loss after admission takes the count back,
/// and at zero it is offered again. A delivered group is never taken back, so a delivered definition is never sent
/// twice.
#[derive(Default)]
pub(crate) struct Ledger {
    /// How far the deltas were offered: each window's starts where the last one's ended.
    position: NamePosition,
    /// Admitted groups not lost, per definition they carry.
    holders: HashMap<Def, u32>,
    /// Definitions whose every carrier was lost, waiting for the next window's delta.
    again: Vec<Def>,
}

impl Ledger {
    /// A group that carried `def` is gone for good. Whether this ledger counted it (else no ledger can offer it
    /// again, and the caller counts it dropped); its last carrier gone, it is offered again.
    pub(crate) fn lost(&mut self, def: Def) -> bool {
        let Some(count) = self.holders.get_mut(&def) else {
            return false;
        };
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.holders.remove(&def);
            #[cfg(test)]
            if broken::forgets_lost_definitions() {
                return true;
            }
            if !self.again.contains(&def) {
                self.again.push(def);
            }
        }
        true
    }
}

/// One session's [`Ledger`], shared by its names, the windows they closed and the worker that admits and loses them.
pub(crate) type SharedLedger = std::rc::Rc<std::cell::RefCell<Ledger>>;

/// The interners' tables, as the deltas built them, and what is not sent yet (§4.4).
#[derive(Default)]
pub(crate) struct Names {
    sites: HashMap<u32, (u32, SiteName)>,
    pages: HashMap<u16, PageLabel>,
    signals: HashMap<u32, String>,
    sites_new: Vec<(u32, u32, SiteName)>,
    names_new: Vec<u32>,
    pages_new: Vec<u16>,
    admitted: SharedLedger,
}

#[derive(Clone, Copy, Default)]
struct NamePosition {
    pages: usize,
    sites: usize,
    signals: usize,
}

impl Names {
    /// The immutable component names in a gesture's captured site, outermost first.
    pub(crate) fn components(&self, mut site: u32) -> Option<Vec<&'static str>> {
        let mut path = Vec::new();
        while site != ROOT_SITE {
            let &(parent, name) = self.sites.get(&site)?;
            if path.len() >= self.sites.len() {
                return None;
            }
            path.push(name.name());
            site = parent;
        }
        path.reverse();
        (!path.is_empty()).then_some(path)
    }

    /// A site's path of kinds, outermost first, hashed (D392): what a perf signature names. A kind is the body's
    /// type and label, so the hash survives a line shift and the interner's numbering; a site this table does not
    /// hold hashes as its id, as [`Self::path`] writes `site#id`.
    pub(crate) fn kind_path(&self, site: u32) -> u64 {
        let mut kinds = Vec::new();
        let mut at = site;
        while at != ROOT_SITE && kinds.len() < 256 {
            let Some((parent, name)) = self.sites.get(&at) else {
                kinds.push([0xff].into_iter().chain(at.to_le_bytes()).collect::<Vec<u8>>());
                break;
            };
            kinds.push(name.kind().to_le_bytes().to_vec());
            at = *parent;
        }
        kinds
            .iter()
            .rev()
            .flatten()
            .fold(0xcbf2_9ce4_8422_2325, |hash: u64, &byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
            })
    }

    fn take(&mut self, delta: NameDelta) {
        match delta {
            NameDelta::Site { id, parent, name } => {
                if self.sites.insert(id, (parent, name)).is_none() {
                    self.sites_new.push((id, parent, name));
                }
            }
            NameDelta::Signal { id, name } => {
                let text = match name {
                    SignalName::Label(label) => label.to_owned(),
                    SignalName::At(at) => format!("{}:{}:{}", at.file(), at.line(), at.column()),
                    _ => format!("signal#{id}"),
                };
                if self.signals.insert(id, text).is_none() {
                    self.names_new.push(id);
                }
            }
            NameDelta::Page { id, name } if self.pages.insert(id, name).is_none() => {
                self.pages_new.push(id);
            }
            _ => {}
        }
    }

    /// A site's path, its parent chain to the root joined by `>`, as the investigator writes it.
    pub(crate) fn path(&self, site: u32) -> String {
        let mut parts = Vec::new();
        let mut at = site;
        while at != ROOT_SITE && parts.len() < 256 {
            let Some((parent, name)) = self.sites.get(&at) else {
                parts.push(format!("site#{at}"));
                break;
            };
            parts.push(name.name().to_owned());
            at = *parent;
        }
        parts.reverse();
        parts.join(">")
    }

    /// A page's name as sent: cut to [`NAME_BYTES`].
    pub(crate) fn page(&self, id: u16) -> String {
        self.page_name(id).0
    }

    pub(crate) fn signal(&self, id: u32) -> String {
        self.signals.get(&id).cloned().unwrap_or_else(|| format!("name#{id}"))
    }

    /// A page's name: what the app set, or the path of the panel that names it.
    fn page_name(&self, id: u16) -> (String, bool, Option<&'static str>) {
        match (id, self.pages.get(&id)) {
            (PAGE_NONE, _) => ("-".to_owned(), false, None),
            (PAGE_OTHER, _) => ("<other>".to_owned(), false, None),
            (_, Some(PageLabel::Named(name))) => {
                let label = page_atom(name);
                if label.len() <= NAME_BYTES {
                    (label, false, None)
                } else {
                    (
                        format!("page-@{:016x}…", page_hash(PAGE_HASH_SEED, name.as_bytes())),
                        true,
                        Some(name),
                    )
                }
            }
            (_, Some(PageLabel::Site(site))) => {
                let mut at = *site;
                let Some((_, leaf)) = self.sites.get(site) else {
                    return (format!("site#{site}"), false, None);
                };
                let mut parts = Vec::new();
                let mut hash = PAGE_HASH_SEED;
                let mut parent_bytes = 0usize;
                // Hash the complete code path even when only its leaf fits on the wire.
                for depth in 0..=self.sites.len() {
                    if at == ROOT_SITE {
                        break;
                    }
                    let Some(&(parent, name)) = self.sites.get(&at) else {
                        hash = page_hash(hash, &at.to_le_bytes());
                        parts.push(format!("site#{at}"));
                        break;
                    };
                    hash = page_hash(hash, &name.code().to_le_bytes());
                    if depth != 0 && parent_bytes <= NAME_BYTES {
                        let part = page_atom(name.name());
                        parent_bytes = parent_bytes.saturating_add(part.len()).saturating_add(1);
                        parts.push(part);
                    }
                    at = parent;
                }
                parts.reverse();
                qualified_page(&parts, leaf.name(), hash)
            }
            _ => (format!("page#{id}"), false, None),
        }
    }

    fn remaining(&self, at: NamePosition) -> usize {
        self.pages_new
            .len()
            .saturating_sub(at.pages)
            .saturating_add(self.sites_new.len().saturating_sub(at.sites))
            .saturating_add(self.names_new.len().saturating_sub(at.signals))
    }

    /// Distinct definitions not admitted yet: past the admitted position, or lost and waiting to be offered again.
    pub(crate) fn pending_count(&self) -> u64 {
        let ledger = self.admitted.borrow();
        let again = ledger
            .again
            .iter()
            .filter(|def| !ledger.holders.contains_key(def))
            .count();
        u64::try_from(self.remaining(ledger.position).saturating_add(again)).unwrap_or(u64::MAX)
    }

    /// Put the definitions whose every carrier was lost back among those not sent yet, unless a group admitted
    /// since carries them.
    fn reoffer(&mut self) {
        let again = std::mem::take(&mut self.admitted.borrow_mut().again);
        for def in again {
            if self.admitted.borrow().holders.contains_key(&def) {
                continue;
            }
            match def {
                Def::Page(id) if self.pages.contains_key(&id) => self.pages_new.push(id),
                Def::Site(id) => {
                    if let Some(&(parent, name)) = self.sites.get(&id) {
                        self.sites_new.push((id, parent, name));
                    }
                }
                Def::Signal(id) if self.signals.contains_key(&id) => self.names_new.push(id),
                _ => {}
            }
        }
    }

    /// The definitions a delta from `from` to `to` carried, onto `out`.
    fn carried(&self, from: NamePosition, to: NamePosition, out: &mut Vec<Def>) {
        let pages = self.pages_new.get(from.pages..to.pages).unwrap_or_default();
        let sites = self.sites_new.get(from.sites..to.sites).unwrap_or_default();
        let signals = self.names_new.get(from.signals..to.signals).unwrap_or_default();
        out.extend(pages.iter().map(|&id| Def::Page(id)));
        out.extend(sites.iter().map(|&(id, _, _)| Def::Site(id)));
        out.extend(signals.iter().map(|&id| Def::Signal(id)));
    }

    /// The delta not sent yet, within about `share` bytes (at least one entry when any wait), and how many of its
    /// names were cut to [`NAME_BYTES`]: pages first, then sites, then signal names. What does not fit stays for the
    /// next log.
    fn delta(&self, at: &mut NamePosition, share: usize) -> (Value, u64) {
        let mut cut = 0u64;
        let mut used = 40usize;
        // Whether `entry` goes in this delta (the first always does); `was` is whether its name was cut.
        let mut fits = |entry: &Value, any: bool, was: bool| {
            let n = serde_json::to_vec(entry)
                .map_or(usize::MAX, |b| b.len())
                .saturating_add(1);
            if any && used.saturating_add(n) > share {
                return false;
            }
            used = used.saturating_add(n);
            cut = cut.saturating_add(u64::from(was));
            true
        };
        let mut taken = 0usize;
        let mut pages = Vec::new();
        for &id in self.pages_new.iter().skip(at.pages) {
            let (text, was, separate_label) = self.page_name(id);
            let entry = match separate_label {
                Some(label) => json!([id, text, clip(label.to_owned()).0]),
                None => json!([id, text]),
            };
            if fits(&entry, taken > 0, was) {
                pages.push(entry);
                taken = taken.saturating_add(1);
            } else {
                break;
            }
        }
        at.pages = at.pages.saturating_add(pages.len());
        let mut sites = Vec::new();
        for &(id, parent, name) in self.sites_new.iter().skip(at.sites) {
            // `name` is for display only; `kind` (type and label) feeds signatures and `code` (the body and the
            // call site) keys every aggregation, so two bodies with one display name stay apart (D392).
            let (text, was) = clip(name.name().to_owned());
            let entry = json!([
                id,
                parent,
                text,
                format!("{:016x}", name.kind()),
                format!("{:016x}", name.code()),
                name.at()
            ]);
            if fits(&entry, taken > 0, was) {
                sites.push(entry);
                taken = taken.saturating_add(1);
            } else {
                break;
            }
        }
        at.sites = at.sites.saturating_add(sites.len());
        let mut names = Vec::new();
        for &id in self.names_new.iter().skip(at.signals) {
            let (sent, was) = clip(self.signal(id));
            let entry = json!([id, sent]);
            if fits(&entry, taken > 0, was) {
                names.push(entry);
                taken = taken.saturating_add(1);
            } else {
                break;
            }
        }
        at.signals = at.signals.saturating_add(names.len());
        (json!({ "sites": sites, "names": names, "pages": pages }), cut)
    }
}

const PAGE_HASH_SEED: u64 = 0xcbf2_9ce4_8422_2325;

fn page_hash(hash: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(hash, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// Reserve the path and code separators, and the escape introducer itself.
fn page_atom(name: &str) -> String {
    if name == "-" {
        return "%2D".to_owned();
    }
    name.replace('%', "%25").replace('>', "%3E").replace('@', "%40")
}

/// Keep the leaf and its distinguishing code when a parent path exceeds the wire budget.
fn qualified_page(parents: &[String], label: &'static str, code: u64) -> (String, bool, Option<&'static str>) {
    let qualified = format!("{}@{code:016x}", page_atom(label));
    if qualified.len() > NAME_BYTES {
        return (format!("site-@{code:016x}…"), true, Some(label));
    }
    let prefix = parents.join(">");
    if parents.is_empty() {
        (qualified, false, None)
    } else if prefix.len().saturating_add(1).saturating_add(qualified.len()) <= NAME_BYTES {
        (format!("{prefix}>{qualified}"), false, None)
    } else if qualified.len().saturating_add('…'.len_utf8()) <= NAME_BYTES {
        (format!("{qualified}…"), true, None)
    } else {
        (format!("site-@{code:016x}…"), true, Some(label))
    }
}

/// `text` as sent: at most [`NAME_BYTES`], ending in `…` when it was cut (X6), and whether it was.
fn clip(text: String) -> (String, bool) {
    if text.len() <= NAME_BYTES {
        return (text, false);
    }
    let mut end = NAME_BYTES.saturating_sub('…'.len_utf8());
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let mut sent = text.get(..end).unwrap_or_default().to_owned();
    sent.push('…');
    (sent, true)
}

/// What `value` takes as JSON.
fn json_bytes(value: &Value) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |v| v.len())
}

/// The window being gathered.
struct Open {
    index: u64,
    frames: u64,
    last_t0_ns: u64,
    pages: BTreeMap<u16, PageStats>,
    /// Every frame's block, back to back (one buffer, no allocation per frame once grown).
    held: Vec<u8>,
    kept: Vec<Kept>,
    /// Frames not held: plain frames past [`MAX_HELD_BYTES`].
    unsent: u64,
    incidents: Vec<PerfIncident>,
}

impl Open {
    fn new(index: u64) -> Self {
        Self {
            index,
            frames: 0,
            last_t0_ns: 0,
            pages: BTreeMap::new(),
            held: Vec::new(),
            kept: Vec::new(),
            unsent: 0,
            incidents: Vec::new(),
        }
    }

    /// Hold `block` for the frames logs. A frame of any interest is always held; a plain one only while the window
    /// holds less than [`MAX_HELD_BYTES`] (the volume share would leave it out anyway).
    fn hold(&mut self, rank: Rank, t0_ns: u64, block: &[u8]) {
        #[cfg(test)]
        if rank == Rank::Detector && broken::drops_detector_frames() {
            self.unsent = self.unsent.saturating_add(1);
            return;
        }
        if rank >= Rank::Baseline && self.held.len().saturating_add(block.len()) > MAX_HELD_BYTES {
            self.unsent = self.unsent.saturating_add(1);
            return;
        }
        let start = self.held.len();
        self.held.extend_from_slice(block);
        self.kept.push(Kept {
            rank,
            t0_ns,
            start,
            end: self.held.len(),
        });
    }
}

/// What a closed window hands on.
pub(crate) struct Closed {
    /// The `window` log, then its `frames` logs.
    pub(crate) logs: Vec<Map<String, Value>>,
    /// End of the profile and name spills, then end of detector/jank data.
    pub(crate) profile_end: usize,
    pub(crate) priority_end: usize,
    admitted: SharedLedger,
    /// After each log that carries names (the window log, then its spills): how many of `defs` it had carried.
    name_ends: Vec<usize>,
    /// The definitions the names logs carry, in order.
    defs: Vec<Def>,
    /// Whether the spool's decision on them was taken: a window dropped undecided gives them back.
    decided: std::cell::Cell<bool>,
}

impl Closed {
    /// The spool admitted the first `lines` of this window's logs (0: none). What they define counts as offered
    /// while that group lives; what the rest would have defined is offered again by the next window (issue 901).
    pub(crate) fn admit_definitions(&self, lines: usize) {
        if self.decided.replace(true) {
            return;
        }
        let carried = self.name_ends.get(..lines).and_then(<[_]>::last).copied().unwrap_or(0);
        let (admitted, declined) = self.defs.split_at(carried.min(self.defs.len()));
        let mut ledger = self.admitted.borrow_mut();
        for &def in admitted {
            #[cfg(test)]
            if broken::offers_admitted_definitions() {
                ledger.again.push(def);
                continue;
            }
            let count = ledger.holders.entry(def).or_default();
            *count = count.saturating_add(1);
        }
        for &def in declined {
            if !ledger.holders.contains_key(&def) && !ledger.again.contains(&def) {
                ledger.again.push(def);
            }
        }
    }

    /// The ledger of the session whose names this window carries.
    pub(crate) fn ledger(&self) -> &SharedLedger {
        &self.admitted
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        self.admit_definitions(0);
    }
}

/// Finds the presents that only draw a shown commit again, as a loop that plays does at each step (D574).
#[derive(Default)]
struct Repeats {
    last: Option<Shown>,
    /// The second whose present was taken.
    second: Option<u64>,
}

/// The last present that reached the screen.
struct Shown {
    sequence: u32,
    commit: u64,
    /// How long after its target it showed.
    lag_ns: u64,
}

impl Repeats {
    /// Whether `present` says nothing the ones before it did not: it shows their commit again, with no input and no
    /// gesture's end (a RUM action names both), within the frame's GPU budget, no later after its target than the one
    /// before, in a second that has one. Lateness is judged against the target, so a pause of the loop is not late.
    fn repeats(&mut self, present: &Present) -> bool {
        let sequence = present.sequence();
        if !present.on_screen() || self.last.as_ref().is_some_and(|last| sequence <= last.sequence) {
            return false;
        }
        let commit = present.commit();
        let lag_ns = present.shown_ns().saturating_sub(present.target_ns());
        let half_frame = present.interval_ns / 2;
        let again = self
            .last
            .replace(Shown {
                sequence,
                commit,
                lag_ns,
            })
            .is_some_and(|last| last.commit == commit && lag_ns <= last.lag_ns.saturating_add(half_frame));
        let second = Some(present.drawing_ns() / 1_000_000_000);
        let repeats = again
            && self.second == second
            && present.members.is_empty()
            && present.gesture.is_none()
            && u64::from(present.gpu_ns()) <= present.interval_ns;
        if !repeats {
            self.second = second;
        }
        repeats
    }
}

/// The windows of one session's records.
pub(crate) struct Windows {
    profile: WindowProfile,
    encoder: FrameEncoder,
    names: Names,
    open: Option<Open>,
    /// The second whose baseline frame was taken.
    second: Option<u64>,
    /// The pool's drop count at the last close.
    dropped_seen: u64,
    presents_dropped: u64,
    gpu_times_lost: u64,
    presents: BTreeMap<u64, Vec<Arc<Present>>>,
    repeats: Repeats,
    window: u16,
    last_closed: Option<u64>,
    perf: Perf,
    rum_errors: Vec<(u64, &'static str, Value)>,
    shown_pages: BTreeMap<(u64, u64), u16>,
    counters: Arc<Counters>,
    /// The bytes the worker's decoration adds to every log, charged to the window's share.
    decoration: usize,
    /// What closed and waits to be handed on.
    ready: Vec<Closed>,
    /// RUM long tasks seen: the frame (its `t0_ns` is when) and how long. RUM dates them.
    long_tasks: Vec<(Head, Duration)>,
}

impl Windows {
    /// `decoration`: the bytes the worker adds to every log (its app and session keys).
    pub(crate) fn new(counters: Arc<Counters>, decoration: usize) -> Self {
        Self {
            profile: WindowProfile::new(),
            encoder: FrameEncoder::default(),
            names: Names::default(),
            open: None,
            second: None,
            dropped_seen: 0,
            presents_dropped: 0,
            gpu_times_lost: 0,
            presents: BTreeMap::new(),
            repeats: Repeats::default(),
            window: 0,
            last_closed: None,
            perf: Perf::default(),
            rum_errors: Vec::new(),
            shown_pages: BTreeMap::new(),
            counters,
            decoration,
            ready: Vec::new(),
            long_tasks: Vec::new(),
        }
    }

    pub(crate) fn name(&mut self, delta: NameDelta) {
        self.names.take(delta);
    }

    pub(crate) fn take_names(&mut self) -> Names {
        std::mem::take(&mut self.names)
    }

    fn stage_present(&mut self, present: Arc<Present>) {
        let index = present
            .drawing_ns()
            .saturating_div(WINDOW_NS)
            .max(self.last_closed.map_or(0, |at| at.saturating_add(1)));
        self.presents.entry(index).or_default().push(present);
    }

    fn shown_page(&self, at: u64) -> u16 {
        self.shown_pages
            .range(..=(at, u64::MAX))
            .next_back()
            .map_or(0, |(_, page)| *page)
    }

    fn close_gesture(&mut self, gesture: &gui::observe::ScrollGesture, at: u64) {
        let page = self.names.page(self.shown_page(at));
        if let Some(incident) = self.perf.gesture(self.window, page, at, gesture, None) {
            self.rum_errors.push(incident.rum());
            let index = at.saturating_div(WINDOW_NS);
            self.open
                .get_or_insert_with(|| Open::new(index))
                .incidents
                .push(incident);
        }
    }

    /// Advance through present-only windows up to the oldest unfinished UI frame.
    fn advance(&mut self, index: u64, dropped: u64) {
        if self.open.as_ref().is_some_and(|open| open.index < index) {
            self.close(None, dropped);
        }
        while let Some((&at, _)) = self.presents.first_key_value() {
            if at >= index || self.open.is_some() {
                break;
            }
            self.open = Some(Open::new(at));
            self.close(None, dropped);
        }
    }

    /// Fold one frame's block in; a frame of a later window closes the open one first. `dropped` is the pool's
    /// drop count so far.
    pub(crate) fn block(&mut self, block: &[u8], dropped: u64) {
        let Some(head) = Head::read(block).filter(|_| encode::block_size_matches(block)) else {
            self.counters.unreadable();
            return;
        };
        let index = head.t0_ns.checked_div(WINDOW_NS).unwrap_or(0);
        // A frame never reopens a window: one that started a moment before the open window's start (`t0` is the
        // later of the grant and the first invalidation) is the open window's.
        self.window = head.window;
        if head.shown_ns != 0 {
            let shown = head.t0_ns.saturating_add(u64::from(head.shown_ns));
            self.shown_pages.insert((shown, head.frame), head.page);
            if self.shown_pages.len() > 4096 {
                self.shown_pages.pop_first();
            }
        }
        self.advance(index, dropped);
        let open = self.open.get_or_insert_with(|| Open::new(index));
        open.frames = open.frames.saturating_add(1);
        open.last_t0_ns = open.last_t0_ns.max(head.t0_ns);
        if !self.profile.add(block) {
            self.counters.unreadable();
        }
        open.pages.entry(head.page).or_default().add(&head, block);
        if let Some(incident) = self.perf.frame(head, block, &self.names) {
            self.rum_errors.push(incident.rum());
            open.incidents.push(incident);
        }
        let second = head.t0_ns.checked_div(1_000_000_000).unwrap_or(0);
        let baseline = self.second != Some(second);
        if baseline {
            self.second = Some(second);
        }
        let rank = if head.detectors != 0 {
            Rank::Detector
        } else if head.missed_vblanks > 0 || head.jank != 0 {
            Rank::Jank
        } else if head.inputs > 0 && head.input_to_shown_us >= LATENCY_BUDGET_US {
            Rank::Latency
        } else if baseline {
            Rank::Baseline
        } else {
            Rank::Rest
        };
        open.hold(rank, head.t0_ns, block);
        let took = Duration::from_nanos(head.ui_work_ns.saturating_add(u64::from(head.render_ns)));
        if took >= LONG_TASK {
            self.long_tasks.push((head, took));
        }
    }

    /// Close the open window, if any: `end_ns` is where the session's time stands when it closes because frames
    /// stopped (the UI side went away), `None` when a later window started.
    pub(crate) fn close(&mut self, end_ns: Option<u64>, dropped: u64) {
        let Some(mut open) = self.open.take() else { return };
        self.last_closed = Some(open.index);
        let t0 = open.index.saturating_mul(WINDOW_NS);
        let dur = end_ns.map_or(WINDOW_NS, |end| {
            end.max(open.last_t0_ns.saturating_add(1))
                .saturating_sub(t0)
                .clamp(1, WINDOW_NS)
        });
        let mut profile = Vec::new();
        if self.profile.encode(PROFILE_SHARE, &mut profile).is_none() {
            // Not even the fully folded profile fits: the window goes without its stacks, all of them counted.
            profile.clear();
            encode::put_varint(&mut profile, u64::from(encode::VERSION));
            encode::put_varint(
                &mut profile,
                u64::try_from(self.profile.stacks())
                    .unwrap_or(u64::MAX)
                    .saturating_add(self.profile.folded()),
            );
            encode::put_varint(&mut profile, 0);
        }
        let mut at = 0usize;
        let folded = encode::get_varint(&profile, &mut at)
            .and_then(|_| encode::get_varint(&profile, &mut at))
            .unwrap_or(0);
        self.profile.clear();
        let pages: Map<String, Value> = open
            .pages
            .iter()
            .map(|(id, stats)| (self.names.page(*id), stats.json()))
            .collect();
        // The pool's drops since the last close, and those a lost window log gave back.
        let frames_dropped = dropped
            .saturating_sub(self.dropped_seen)
            .saturating_add(self.counters.take_count("frames_dropped"));
        self.dropped_seen = dropped;
        let mut window = base("window", "window profile");
        window.insert("window_index".to_owned(), Value::from(open.index));
        window.insert("rules_version".to_owned(), Value::from(crate::incidents::RULES_VERSION));
        window.insert("t0_ns".to_owned(), Value::from(t0));
        window.insert("dur_ns".to_owned(), Value::from(dur));
        window.insert("frames".to_owned(), Value::from(open.frames));
        window.insert("frames_dropped".to_owned(), Value::from(frames_dropped));
        let presents_dropped =
            std::mem::take(&mut self.presents_dropped).saturating_add(self.counters.take_count("presents_dropped"));
        let gpu_times_lost =
            std::mem::take(&mut self.gpu_times_lost).saturating_add(self.counters.take_count("gpu_times_lost"));
        window.insert("presents_dropped".to_owned(), presents_dropped.into());
        window.insert("gpu_times_lost".to_owned(), gpu_times_lost.into());
        window.insert("profile_folded".to_owned(), Value::from(folded));
        window.insert("pages".to_owned(), Value::Object(pages));
        window.insert("profile".to_owned(), Value::from(encode::blob(&profile)));
        let (resident, cpu_us) = crate::usage();
        window.insert("resident_bytes".to_owned(), Value::from(resident));
        window.insert("cpu_us".to_owned(), cpu_us.into());
        for (key, counter) in self.counters.taken() {
            window.insert(format!("dropped.{key}"), Value::from(counter));
        }
        // These counts depend on the chooser. Reserve their full decimal width
        // so the final summary cannot grow past the space charged here.
        for key in [
            "frames_sent",
            "frames_unsent",
            "presents_sent",
            "presents_unsent",
            "presents_repeated",
            "incidents_unsent",
        ] {
            window.insert(key.to_owned(), u64::MAX.into());
        }
        // Names come before frames (X6). Charge each log against the active minute share (D310).
        let budget = window_bytes();
        let own = decorated_len(&window, self.decoration).saturating_add(NAME_KEYS_BYTES);
        let mut left = budget.saturating_sub(own);
        // What a lost group took with it goes first in line after what was never sent (issue 901).
        self.names.reoffer();
        let start = self.names.admitted.borrow().position;
        let mut position = start;
        let (names, cut) = self
            .names
            .delta(&mut position, LOG_CEILING.saturating_sub(own).min(left));
        let mut defs = Vec::new();
        self.names.carried(start, position, &mut defs);
        let mut name_ends = vec![defs.len()];
        let mut offered = position;
        left = left.saturating_sub(json_bytes(&names));
        window.insert("names".to_owned(), names);
        if cut > 0 {
            window.insert("names_cut".to_owned(), Value::from(cut));
        }
        let mut logs = vec![window];
        // Names past the window log go on in `frames` logs with no record, which the investigator merges like any
        // delta, as far as the share goes; the rest wait for the next window's share. The last window sends them all.
        let last = end_ns.is_some();
        let empty = frames_log(open.index, &[], &[], self.encoder.frames_blob(&[], self.window, &[]));
        let spill_overhead = decorated_len(&empty, self.decoration).saturating_add(NAME_KEYS_BYTES);
        while self.names.remaining(position) > 0 {
            let limit = if last { LOG_CEILING } else { left.min(LOG_CEILING) };
            let room = limit.saturating_sub(spill_overhead);
            if !last && room < MIN_NAMES_ROOM {
                break;
            }
            let mut spill = empty.clone();
            let from = position;
            let (names, cut) = self.names.delta(&mut position, room);
            spill.insert("names".to_owned(), names);
            if cut > 0 {
                spill.insert("names_cut".to_owned(), Value::from(cut));
            }
            let bytes = decorated_len(&spill, self.decoration);
            if bytes > LOG_CEILING {
                break;
            }
            self.names.carried(from, position, &mut defs);
            name_ends.push(defs.len());
            offered = position;
            left = left.saturating_sub(bytes);
            logs.push(spill);
        }
        // Each definition has one window to carry it at a time: the next starts past these, and the spool's
        // decision on this one hands back what it does not take (issue 901).
        self.names.admitted.borrow_mut().position = offered;
        let mut presents = Vec::new();
        while self.presents.first_key_value().is_some_and(|(at, _)| *at <= open.index) {
            if let Some((_, batch)) = self.presents.pop_first() {
                presents.extend(batch);
            }
        }
        for present in &presents {
            if let Some(gesture) = present.slow_gesture() {
                let at = present.shown_ns();
                let page = self.names.page(self.shown_page(at));
                if let Some(incident) = self.perf.gesture(self.window, page, at, &gesture, Some(present)) {
                    self.rum_errors.push(incident.rum());
                    open.incidents.push(incident);
                }
            }
        }
        // D574: the local trace and RUM took every present in `Collector::drain`; leave none out before that.
        presents.sort_by_key(|present| present.sequence());
        let drawn = presents.len();
        presents.retain(|present| !self.repeats.repeats(present));
        let presents_repeated = drawn.saturating_sub(presents.len());
        let profile_end = logs.len();
        let mut incidents_unsent = 0u64;
        for incident in std::mem::take(&mut open.incidents) {
            let bytes = decorated_len(&incident.log, self.decoration);
            if bytes > left {
                incidents_unsent = incidents_unsent.saturating_add(1);
                continue;
            }
            left = left.saturating_sub(bytes);
            logs.push(incident.log);
        }
        let chosen = choose(&mut self.encoder, &open, &presents, self.window, left, self.decoration);
        let priority_end = logs.len().saturating_add(chosen.priority_logs);
        logs.extend(chosen.logs);
        let unsent = chosen.unsent.saturating_add(open.unsent);
        if let Some(window) = logs.first_mut() {
            window.insert("frames_sent".to_owned(), Value::from(chosen.sent));
            window.insert("frames_unsent".to_owned(), Value::from(unsent));
            window.insert("presents_sent".to_owned(), chosen.presents_sent.into());
            window.insert("presents_unsent".to_owned(), chosen.presents_unsent.into());
            window.insert("presents_repeated".to_owned(), presents_repeated.into());
            window.insert("incidents_unsent".to_owned(), incidents_unsent.into());
        }
        self.ready.push(Closed {
            logs,
            profile_end,
            priority_end,
            admitted: self.names.admitted.clone(),
            name_ends,
            defs,
            decided: std::cell::Cell::new(false),
        });
    }

    /// What closed since the last call, and the long tasks seen.
    pub(crate) fn take(&mut self) -> (Vec<Closed>, Vec<(Head, Duration)>) {
        (std::mem::take(&mut self.ready), std::mem::take(&mut self.long_tasks))
    }
}

/// A `frames` log of window `index` holding `blocks`.
fn frames_log(index: u64, blocks: &[&[u8]], presents: &[&Present], blob: String) -> Map<String, Value> {
    let mut log = base("frames", "frame records");
    log.insert("window_index".to_owned(), Value::from(index));
    log.insert(
        "frames".to_owned(),
        Value::from(u64::try_from(blocks.len()).unwrap_or(u64::MAX)),
    );
    if !presents.is_empty() {
        log.insert("presents".to_owned(), presents.len().into());
    }
    log.insert("blob".to_owned(), Value::from(blob));
    log
}

/// A window's `frames` logs and what they left out.
struct Chosen {
    logs: Vec<Map<String, Value>>,
    priority_logs: usize,
    sent: u64,
    unsent: u64,
    presents_sent: u64,
    presents_unsent: u64,
}

fn decorated_len(log: &Map<String, Value>, decoration: usize) -> usize {
    // Joining the two nonempty JSON objects removes two braces and inserts one comma.
    encode::json_len(log).saturating_add(decoration.saturating_sub(1))
}

enum Record<'a> {
    Frame(&'a [u8]),
    Present(&'a Present),
}

/// Each candidate is charged at its exact JSON size. The measured size only
/// guides the next candidate count. No trial becomes a log until it fits.
fn choose(
    encoder: &mut FrameEncoder,
    open: &Open,
    presents: &[Arc<Present>],
    window: u16,
    budget: usize,
    decoration: usize,
) -> Chosen {
    let mut order: Vec<_> = open
        .kept
        .iter()
        .filter_map(|k| Some((k.rank, k.t0_ns, Record::Frame(open.held.get(k.start..k.end)?))))
        .collect();
    order.extend(presents.iter().map(|present| {
        let rank = if present.members.is_empty() {
            Rank::Rest
        } else {
            Rank::Latency
        };
        (rank, present.drawing_ns(), Record::Present(present))
    }));
    order.sort_by_key(|(rank, at, _)| (*rank, *at));
    let mut chosen = Chosen {
        logs: Vec::new(),
        priority_logs: 0,
        sent: 0,
        unsent: 0,
        presents_sent: 0,
        presents_unsent: 0,
    };
    let (priority, rest) = order.split_at(order.partition_point(|(rank, _, _)| *rank <= Rank::Jank));
    let mut left = budget;
    let mut frames = Vec::new();
    let mut shown = Vec::new();
    let mut blocks = Vec::new();
    for (is_priority, group) in [(true, priority), (false, rest)] {
        let mut remaining = group;
        while !remaining.is_empty() && left > decoration {
            let limit = left.min(FRAMES_LOG_TARGET);
            // Start with at most one 120 Hz window of records, including its presents.
            let mut count = remaining.len().min(TRIAL_RECORDS);
            let mut accepted = None;
            for attempt in 0..3 {
                let Some(prefix) = remaining.get(..count) else { break };
                frames.clear();
                shown.clear();
                for (_, at, record) in prefix {
                    match record {
                        Record::Frame(block) => frames.push((*at, *block)),
                        Record::Present(present) => shown.push(*present),
                    }
                }
                frames.sort_by_key(|(at, _)| *at);
                shown.sort_by_key(|present| present.sequence());
                blocks.clear();
                blocks.extend(frames.iter().map(|(_, block)| *block));
                let blob = encoder.frames_blob(&blocks, window, &shown);
                let log = frames_log(open.index, &blocks, &shown, blob);
                let size = decorated_len(&log, decoration);
                if size <= limit {
                    accepted = Some((log, size, count, blocks.len(), shown.len()));
                    break;
                }
                if count == 1 {
                    break;
                }
                // If the first proportional trim still overshoots, use a slightly smaller
                // final candidate. The budget always uses the measured size.
                let target = if attempt == 0 {
                    limit
                } else {
                    limit.saturating_sub(limit / 25)
                };
                count = count
                    .saturating_mul(target)
                    .checked_div(size)
                    .unwrap_or(1)
                    .clamp(1, count.saturating_sub(1));
            }
            let Some((log, size, count, frames_count, presents_count)) = accepted else {
                break;
            };
            left = left.saturating_sub(size);
            chosen.sent = chosen
                .sent
                .saturating_add(u64::try_from(frames_count).unwrap_or(u64::MAX));
            chosen.presents_sent = chosen
                .presents_sent
                .saturating_add(u64::try_from(presents_count).unwrap_or(u64::MAX));
            chosen.logs.push(log);
            remaining = remaining.get(count..).unwrap_or_default();
        }
        if is_priority {
            chosen.priority_logs = chosen.logs.len();
            if !remaining.is_empty() {
                break;
            }
        }
    }
    chosen.unsent = u64::try_from(open.kept.len())
        .unwrap_or(u64::MAX)
        .saturating_sub(chosen.sent);
    chosen.presents_unsent = u64::try_from(presents.len())
        .unwrap_or(u64::MAX)
        .saturating_sub(chosen.presents_sent);
    chosen
}

/// The worker's side of the engine's record pool: the feed it waits on and the windows it folds the blocks into.
pub(crate) struct Collector {
    feed: Feed,
    /// The local frame trace (D489), when on.
    trace: Option<crate::trace::Writer>,
    windows: Windows,
    frames: Frames,
    /// The feed belongs to one OS window. Its identity comes from the first valid UI block.
    identified: bool,
    presents_dropped_seen: u64,
    gpu_times_lost_seen: u64,
}

impl Collector {
    pub(crate) fn names(&self) -> &Names {
        &self.windows.names
    }

    pub(crate) fn take_names(&mut self) -> Names {
        self.windows.take_names()
    }

    pub(crate) fn new(feed: Feed, windows: Windows, trace: Option<crate::trace::Writer>) -> Self {
        Self {
            feed,
            windows,
            trace,
            frames: Frames::default(),
            identified: false,
            presents_dropped_seen: 0,
            gpu_times_lost_seen: 0,
        }
    }

    /// Wait until the UI side or a [`gui::profile::FeedWaker`] wakes the worker (D311): with no timer when `timeout`
    /// is `None`, else at most once for `timeout` (D313: only while the worker holds what must go by a deadline).
    pub(crate) fn wait(&self, deadline: Option<Instant>) {
        let deadline = match (deadline, self.frames.deadline()) {
            (Some(work), Some(join)) => Some(work.min(join)),
            (work, join) => work.or(join),
        };
        // `false` is a timeout, an early return, or the UI side gone with its last wake taken: the caller's
        // deadline and the drain after it tell which.
        let _ = match deadline {
            Some(at) => self.feed.wait_timeout(at.saturating_duration_since(Instant::now())),
            None => self.feed.wait(),
        };
    }

    /// Fold in what the pool holds: `true` once the UI side is gone and its last window closed.
    pub(crate) fn drain(&mut self, rum: Option<&mut Rum>) -> bool {
        self.drain_to(false, rum)
    }

    fn drain_to(&mut self, stop: bool, mut rum: Option<&mut Rum>) -> bool {
        // Seen before the drain, so the drain after it takes every block written.
        let closed = stop || self.feed.is_closed();
        let windows = &mut self.windows;
        let frames = &mut self.frames;
        let mut observed = Vec::new();
        let trace = &mut self.trace;
        self.feed.drain(|block, handled| {
            if let Some(t) = trace.as_mut() {
                t.frame(block);
            }
            if let Some(head) = Head::read(block) {
                self.identified = true;
                windows.window = head.window;
                frames.push(head, block, handled);
                if rum.is_some() {
                    observed.push(head);
                }
            } else {
                windows.counters.unreadable();
            }
        });
        // After the blocks: every name a drained block holds was sent before it, and so was the wall anchor that
        // dates it (D1). RUM takes the anchors before it dates the frames.
        let mut walls = Vec::new();
        self.feed.names(|delta| match delta {
            NameDelta::Wall { from_ns, epoch_ms } => {
                if let Some(t) = trace.as_mut() {
                    t.wall(from_ns, epoch_ms);
                }
                walls.push((from_ns, epoch_ms));
            }
            delta => windows.name(delta),
        });
        if let Some(rum) = rum.as_deref_mut() {
            for (from_ns, epoch_ms) in walls {
                rum.anchor(from_ns, epoch_ms);
            }
            for head in observed {
                rum.frame(head, || windows.names.page(head.page));
            }
        }
        self.feed.presents(|header, shows| {
            if let Some(t) = trace.as_mut() {
                t.present(header, shows.interval_ns);
            }
            if let Some(present) = Present::read(header, shows) {
                let present = frames.present(present, shows);
                if let Some(rum) = rum.as_deref_mut() {
                    rum.present(&present);
                }
                windows.stage_present(present);
            } else {
                windows.presents_dropped = windows.presents_dropped.saturating_add(1);
            }
        });
        if let Some(t) = trace.as_mut() {
            t.flush();
        }
        let mut slow_gestures = Vec::new();
        frames.gestures(&mut self.feed, &mut slow_gestures);
        let lost = self.feed.presents_dropped();
        windows.presents_dropped = windows
            .presents_dropped
            .saturating_add(lost.saturating_sub(self.presents_dropped_seen));
        self.presents_dropped_seen = lost;
        let lost = self.feed.gpu_times_lost();
        windows.gpu_times_lost = windows
            .gpu_times_lost
            .saturating_add(lost.saturating_sub(self.gpu_times_lost_seen));
        self.gpu_times_lost_seen = lost;
        let dropped = self.feed.dropped();
        let now = gui::clock::nanos(Instant::now());
        for block in frames.finish(now, closed) {
            windows.block(&block, dropped);
        }
        if closed && !self.identified {
            // The feed has no OS window ID of its own. Never publish scoped
            // identities when even the first UI record was unavailable.
            for (_, batch) in std::mem::take(&mut windows.presents) {
                windows.presents_dropped = windows
                    .presents_dropped
                    .saturating_add(u64::try_from(batch.len()).unwrap_or(u64::MAX));
            }
        }
        if let Some((&latest, _)) = windows.presents.last_key_value() {
            let through = frames
                .oldest()
                .map_or(latest, |t0| latest.min(t0.saturating_div(WINDOW_NS)));
            if self.identified || closed {
                windows.advance(through, dropped);
                windows.open.get_or_insert_with(|| Open::new(through));
            }
        }
        if closed {
            frames.gestures(&mut self.feed, &mut slow_gestures);
        }
        if self.identified {
            for gesture in slow_gestures {
                windows.close_gesture(&gesture, now);
            }
        }
        if closed {
            if windows.open.is_none() && (windows.presents_dropped != 0 || windows.gpu_times_lost != 0) {
                windows.open = Some(Open::new(now.saturating_div(WINDOW_NS)));
            }
            windows.close(Some(now), dropped);
        }
        closed
    }

    /// Telemetry stops while the UI side may still draw: what it wrote is folded in and the open window closed.
    pub(crate) fn stop(&mut self, rum: Option<&mut Rum>) {
        self.drain_to(true, rum);
    }

    /// What closed since the last call, and the long tasks seen.
    pub(crate) fn take(&mut self) -> (Vec<Closed>, Vec<(Head, Duration)>) {
        self.windows.take()
    }

    pub(crate) fn take_perf(&mut self) -> Vec<(u64, &'static str, Value)> {
        std::mem::take(&mut self.windows.rum_errors)
    }
}

/// A broken sender, for a referee's test to catch (class 11): on this thread it leaves every detector frame out,
/// counted unsent, so its counts still add up; or it forgets a definition whose last carrier was lost, as before
/// issue 901, counting nothing; or it offers a delivered definition again, which then arrives twice.
#[cfg(test)]
pub(crate) mod broken {
    use std::cell::Cell;

    thread_local! {
        static DROPS_DETECTOR_FRAMES: Cell<bool> = const { Cell::new(false) };
        static FORGETS_LOST_DEFINITIONS: Cell<bool> = const { Cell::new(false) };
    }

    /// Lose definitions with their carriers on this thread until the guard drops.
    pub(crate) fn forget_lost_definitions() -> Remembers {
        FORGETS_LOST_DEFINITIONS.set(true);
        Remembers
    }

    pub(super) fn forgets_lost_definitions() -> bool {
        FORGETS_LOST_DEFINITIONS.get()
    }

    /// Lost definitions are offered again when this drops.
    pub(crate) struct Remembers;

    impl Drop for Remembers {
        fn drop(&mut self) {
            FORGETS_LOST_DEFINITIONS.set(false);
        }
    }

    thread_local! {
        static OFFERS_ADMITTED_DEFINITIONS: Cell<bool> = const { Cell::new(false) };
    }

    /// Offer every admitted definition again on this thread, as if its group were lost, until the guard drops: a
    /// delivered definition is then sent twice.
    pub(crate) fn offer_admitted_definitions() -> Admits {
        OFFERS_ADMITTED_DEFINITIONS.set(true);
        Admits
    }

    pub(super) fn offers_admitted_definitions() -> bool {
        OFFERS_ADMITTED_DEFINITIONS.get()
    }

    /// Admitted definitions stay admitted when this drops.
    pub(crate) struct Admits;

    impl Drop for Admits {
        fn drop(&mut self) {
            OFFERS_ADMITTED_DEFINITIONS.set(false);
        }
    }

    /// Break this thread's sender until the guard drops.
    pub(crate) fn drop_detector_frames() -> Mended {
        DROPS_DETECTOR_FRAMES.set(true);
        Mended
    }

    pub(super) fn drops_detector_frames() -> bool {
        DROPS_DETECTOR_FRAMES.get()
    }

    /// The sender works again when this drops.
    pub(crate) struct Mended;

    impl Drop for Mended {
        fn drop(&mut self) {
            DROPS_DETECTOR_FRAMES.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's block: a `FrameRecord` with these fields and an attribution block of `entries` entries.
    fn block(t0_ns: u64, page: u16, missed: u16, entries: u16) -> Vec<u8> {
        let mut b = vec![0u8; encode::RECORD_BYTES];
        b[0] = 1;
        b[4..6].copy_from_slice(&page.to_le_bytes());
        b[24..32].copy_from_slice(&t0_ns.to_le_bytes());
        b[40 + 4 * 3..40 + 4 * 4].copy_from_slice(&2_000_000u32.to_le_bytes());
        b[96..98].copy_from_slice(&missed.to_le_bytes());
        b.extend_from_slice(&[1, 0]);
        b.extend_from_slice(&entries.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        for i in 0..u32::from(entries) {
            // site, cause (Signal kind), phase Layout, op LayoutRun, flags, count, unchanged, self, max
            b.extend_from_slice(&i.saturating_add(2).to_le_bytes());
            b.extend_from_slice(&((1u32 << 28) | i).to_le_bytes());
            b.extend_from_slice(&[3, 10, 0, 0]);
            for v in [4u32, 2, 1000, 400] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b
    }

    /// [`block`] with times that differ frame to frame and entry to entry, as a real frame's do: it compresses as
    /// little as real records.
    fn noisy_block(t0_ns: u64, page: u16, missed: u16, entries: u16) -> Vec<u8> {
        let mut b = block(t0_ns, page, missed, entries);
        let mut state = t0_ns.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        // Each entry's self time and worst time (its last 8 bytes).
        for entry in b
            .get_mut(encode::RECORD_BYTES.saturating_add(8)..)
            .unwrap()
            .as_chunks_mut::<28>()
            .0
        {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            entry.get_mut(20..).unwrap().copy_from_slice(&state.to_le_bytes());
        }
        b
    }

    use crate::testkit::{decode_blobs, read_hex};

    fn windows() -> Windows {
        Windows::new(Arc::new(Counters::default()), 200)
    }

    fn closed(w: &mut Windows) -> Vec<Vec<Map<String, Value>>> {
        w.take()
            .0
            .into_iter()
            .map(|mut c| std::mem::take(&mut c.logs))
            .collect()
    }

    /// §7: `window_index` is the frame's session time over 10 s as a JSON integer, never narrowed: 7.6 days into a
    /// session it is past what a u16 holds.
    #[test]
    fn a_window_index_is_never_narrowed() {
        let mut w = windows();
        let t0 = 8 * 24 * 3600 * 1_000_000_000u64;
        w.block(&block(t0, 0, 0, 1), 0);
        w.close(Some(t0 + 5), 0);
        let logs = closed(&mut w);
        let window = &logs[0][0];
        assert_eq!(window["window_index"], Value::from(69_120u64));
        assert_eq!(window["t0_ns"], Value::from(69_120u64 * WINDOW_NS));
        assert_eq!(window["frames"], Value::from(1u64));
    }

    /// A frame of a later window closes the open one, with a full window's duration; the last closes at its end.
    #[test]
    fn a_later_frame_closes_the_window() {
        let mut w = windows();
        w.block(&block(1_000, 0, 0, 2), 0);
        w.block(&block(9_000_000_000, 0, 0, 2), 0);
        assert!(closed(&mut w).is_empty());
        w.block(&block(10_000_000_100, 0, 0, 2), 3);
        let first = closed(&mut w);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0][0]["window_index"], Value::from(0u64));
        assert_eq!(first[0][0]["dur_ns"], Value::from(WINDOW_NS));
        assert_eq!(first[0][0]["frames"], Value::from(2u64));
        assert_eq!(first[0][0]["frames_dropped"], Value::from(3u64));
        w.close(Some(12_000_000_000), 3);
        let last = closed(&mut w);
        assert_eq!(last[0][0]["window_index"], Value::from(1u64));
        assert_eq!(last[0][0]["dur_ns"], Value::from(2_000_000_000u64));
        assert_eq!(last[0][0]["frames_dropped"], Value::from(0u64));
    }

    /// §6: missed vblanks first, then a baseline frame each second; the frames logs stay within the window's share
    /// of the active minute (D297), and what is left out is counted.
    #[test]
    fn frames_logs_keep_the_interesting_frames_within_the_volume() {
        // A busy 120 Hz window whose every frame is heavier than its share allows, one in 7 missing a vblank.
        let mut w = windows();
        let mut missed = 0u64;
        for i in 0..1200u64 {
            let t0 = i * 8_333_333;
            let miss = u16::from(i % 7 == 0);
            missed += u64::from(miss);
            w.block(&noisy_block(t0, 1, miss, 120), 0);
        }
        w.close(Some(10_000_000_000), 0);
        let logs = &closed(&mut w)[0];
        let window = &logs[0];
        let frames: Vec<&Map<String, Value>> = logs.iter().filter(|l| l["kind"] == "frames").collect();
        let sent: u64 = frames.iter().map(|l| l["frames"].as_u64().unwrap()).sum();
        let unsent = window["frames_unsent"].as_u64().unwrap();
        assert_eq!(window["frames_sent"].as_u64(), Some(sent));
        assert!(sent > 0 && unsent > 0, "sent {sent}, unsent {unsent}");
        assert_eq!(sent + unsent, 1200, "every frame is sent or counted (D310)");
        // The jank frames go first: as many of them as the share holds, before any other.
        let mut missed_sent = 0u64;
        let blobs: Vec<_> = frames.iter().map(|f| f["blob"].as_str().unwrap()).collect();
        let records = decode_blobs(&blobs).unwrap();
        for decoded in records.as_array().unwrap() {
            for row in decoded[0].as_array().unwrap() {
                missed_sent += u64::from(u16::from_le_bytes(read_hex(row.as_str().unwrap(), 96)));
            }
        }
        assert_eq!(
            missed_sent,
            missed.min(sent),
            "jank frames first: {missed_sent} of {sent}"
        );
        let bytes: usize = logs.iter().map(encode::json_len).sum();
        assert!(bytes <= window_bytes(), "{bytes} bytes over {}", window_bytes());
        for f in &frames {
            assert!(
                encode::json_len(f) <= FRAMES_LOG_TARGET + 4_000,
                "{}",
                encode::json_len(f)
            );
        }
    }

    /// D310: a window whose frames fit its share sends every one of them.
    #[test]
    fn every_frame_goes_when_the_share_holds() {
        let mut w = windows();
        for i in 0..600u64 {
            w.block(&block(i * 16_666_666, 1, 0, 6), 0);
        }
        w.close(Some(10_000_000_000), 0);
        let logs = &closed(&mut w)[0];
        assert_eq!(logs[0]["frames_sent"], Value::from(600u64));
        assert_eq!(logs[0]["frames_unsent"], Value::from(0u64));
    }

    /// Pages are keyed by name; spreads are in µs and `ui` leaves out shape and forgiven.
    #[test]
    fn pages_are_keyed_by_name() {
        let mut w = windows();
        w.name(NameDelta::Page {
            id: 1,
            name: PageLabel::Named("Home"),
        });
        w.block(&block(1_000, 1, 0, 3), 0);
        w.block(&block(2_000, 0, 1, 0), 0);
        w.close(Some(3_000), 0);
        let logs = &closed(&mut w)[0];
        let pages = logs[0]["pages"].as_object().unwrap();
        let home = &pages["Home"];
        assert_eq!(home["frames"], Value::from(1u64));
        assert_eq!(home["phases_us"]["build"]["p50"], Value::from(2_000u64));
        assert_eq!(home["phases_us"]["ui"]["max"], Value::from(2_000u64));
        assert_eq!(home["waste"]["ops"], Value::from(12u64));
        assert_eq!(home["waste"]["unchanged"], Value::from(6u64));
        assert_eq!(home["waste"]["waste_ns"], Value::from(1_500u64));
        assert_eq!(pages["-"]["missed_vblanks"], Value::from(1u64));
        assert_eq!(logs[0]["names"]["pages"], json!([[1, "Home"]]));
    }

    #[test]
    fn page_identity_preserves_literal_delimiters_and_site_codes() {
        let mut w = windows();
        let label = "Ops::Queue@night";
        w.name(NameDelta::Page {
            id: 1,
            name: PageLabel::Named(label),
        });
        assert_eq!(w.names.page(1), "Ops::Queue%40night");
        w.name(NameDelta::Site {
            id: 1,
            parent: 0,
            name: SiteName::testing_engine("Parent>%40"),
        });
        for (id, ty) in [(2, std::any::TypeId::of::<u8>()), (3, std::any::TypeId::of::<u16>())] {
            w.name(NameDelta::Site {
                id,
                parent: 1,
                name: SiteName::testing_body(ty, "app::panel", Some(label), std::panic::Location::caller()),
            });
            w.name(NameDelta::Page {
                id: u16::try_from(id).unwrap(),
                name: PageLabel::Site(id),
            });
        }
        assert!(w.names.page(2).starts_with("Parent%3E%2540>Ops::Queue%40night@"));
        assert_ne!(w.names.page(2), w.names.page(3));
        let punctuation = Box::leak("@>".repeat(120).into_boxed_str());
        w.name(NameDelta::Page {
            id: 4,
            name: PageLabel::Named(punctuation),
        });
        w.block(&block(1_000, 4, 0, 1), 0);
        w.close(Some(2_000), 0);
        let logs = closed(&mut w);
        let row = logs[0][0]["names"]["pages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r[0] == 4)
            .unwrap();
        assert_eq!(row[2], *punctuation, "escaping must not shorten an in-budget label");
    }

    #[test]
    fn field_send_b_perf_incidents_are_deduplicated_per_minute() {
        let mut w = windows();
        w.name(NameDelta::Page {
            id: 7,
            name: PageLabel::Named("Settings"),
        });
        for (frame, at) in [1_u64, 2, 3, 4, 60_000_000_001].into_iter().enumerate() {
            let mut bytes = block(at, 7, 0, 1);
            bytes[8..16].copy_from_slice(&u64::try_from(frame + 1).unwrap().to_le_bytes());
            if frame >= 2 {
                bytes[256..260].copy_from_slice(&4_u32.to_le_bytes());
            }
            w.block(&bytes, 0);
        }
        w.close(Some(60_000_000_010), 0);
        let logs = closed(&mut w);
        let incidents: Vec<_> = logs.iter().flatten().filter(|l| l["kind"] == "incident").collect();
        assert_eq!(incidents.len(), 2);
        assert_eq!(incidents[0]["incident.detector"], "remount");
        assert_eq!(incidents[0]["incident.signature"], incidents[1]["incident.signature"]);
        assert_eq!(incidents[0]["page"], "Settings");
        let text = incidents[0]["blob"].as_str().unwrap();
        let records = decode_blobs(&[text]).unwrap();
        assert_eq!(records[0][0].as_array().unwrap().len(), 3);
        assert!(text.len() <= 32 * 1024);
    }

    /// R4: the window log and every perf incident name the version of the rules that judged their frames, so a
    /// series never mixes two definitions of a detector.
    #[test]
    fn window_logs_and_perf_incidents_name_their_rules_version() {
        let mut w = windows();
        let mut bytes = block(1, 7, 0, 1);
        bytes[8..16].copy_from_slice(&1_u64.to_le_bytes());
        bytes[256..260].copy_from_slice(&4_u32.to_le_bytes());
        w.block(&bytes, 0);
        w.close(Some(10), 0);
        let logs = &closed(&mut w)[0];
        let version = Value::from(crate::incidents::RULES_VERSION);
        assert_eq!(logs[0]["kind"], "window");
        assert_eq!(logs[0].get("rules_version"), Some(&version));
        let incident = logs.iter().find(|l| l["kind"] == "incident").unwrap();
        assert_eq!(incident.get("rules_version"), Some(&version));
    }

    /// Issue 118 (D392): a perf signature hashes the top site's kinds, so two bodies with one display name sign apart
    /// while one body moved to another line signs the same.
    #[test]
    fn a_perf_signature_parts_bodies_of_one_name_and_survives_a_line_shift() {
        let sign = |name: SiteName| {
            let mut w = windows();
            w.name(NameDelta::Site { id: 2, parent: 0, name });
            let mut bytes = block(1, 7, 0, 1);
            bytes[8..16].copy_from_slice(&1_u64.to_le_bytes());
            bytes[256..260].copy_from_slice(&4_u32.to_le_bytes());
            w.block(&bytes, 0);
            w.close(Some(10), 0);
            let logs = &closed(&mut w)[0];
            let incident = logs.iter().find(|l| l["kind"] == "incident").unwrap();
            assert_eq!(incident["top"][0]["site"], "Card");
            incident["incident.signature"].as_str().unwrap().to_owned()
        };
        let here = std::panic::Location::caller();
        let below = {
            #[track_caller]
            fn at() -> &'static std::panic::Location<'static> {
                std::panic::Location::caller()
            }
            at()
        };
        let (a, b) = (std::any::TypeId::of::<u8>(), std::any::TypeId::of::<u16>());
        let alpha = sign(SiteName::testing_body(a, "alpha::Card", None, here));
        let beta = sign(SiteName::testing_body(b, "beta::Card", None, here));
        let shifted = sign(SiteName::testing_body(a, "alpha::Card", None, below));
        let labelled = sign(SiteName::testing_body(a, "alpha::Card", Some("Card"), here));
        assert_ne!(alpha, beta, "two bodies named Card sign apart");
        assert_eq!(alpha, shifted, "a line shift keeps the signature");
        assert_ne!(alpha, labelled, "a label is part of a kind");
    }

    /// D574: a loop that plays draws one commit again at each step. One of them a second goes, with every present that
    /// says more, and the window counts the others.
    #[test]
    fn a_loops_redraws_go_once_a_second_and_are_counted() {
        const STEP: u64 = 16_666_667;
        // (sequence, commit, when it was aimed at, how long after that it showed or `None`, GPU time)
        let present = |sequence: u32, commit: u64, target: u64, lag: Option<u64>, gpu: u32| {
            let mut header = [0; encode::PRESENT_BYTES];
            header[0] = 2;
            header[4..8].copy_from_slice(&gpu.to_le_bytes());
            header[8..16].copy_from_slice(&commit.to_le_bytes());
            header[24..32].copy_from_slice(&target.to_le_bytes());
            header[32..40].copy_from_slice(&(target - STEP / 2).to_le_bytes());
            header[48..56].copy_from_slice(&lag.map_or(0, |lag| target + lag).to_le_bytes());
            header[56..60].copy_from_slice(&sequence.to_le_bytes());
            Arc::new(Present {
                drawn: None,
                header,
                members: Vec::new(),
                interval_ns: STEP,
                gesture: None,
            })
        };
        let on_time = Some(STEP);
        let at = |step: u64| 10_000_000 + step * STEP;
        let sent = |presents: &[Arc<Present>]| {
            let mut w = windows();
            for present in presents {
                w.stage_present(Arc::clone(present));
            }
            w.advance(1, 0);
            let logs = closed(&mut w).remove(0);
            let blobs: Vec<_> = logs.iter().filter_map(|log| log.get("blob")?.as_str()).collect();
            let mut sequences: Vec<u32> = decode_blobs(&blobs)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|blob| blob[1].as_array().unwrap().clone())
                .map(|row| u32::from_le_bytes(read_hex(row[0].as_str().unwrap(), 56)))
                .collect();
            sequences.sort_unstable();
            assert_eq!(logs[0]["presents_unsent"], 0);
            (sequences, logs[0]["presents_repeated"].as_u64())
        };
        // Two seconds of one commit: the first, and one in each second after it.
        let mut playing: Vec<_> = (0..120u32)
            .map(|i| present(i + 1, 7, at(u64::from(i)), on_time, 500_000))
            .collect();
        assert_eq!(sent(&playing), (vec![1, 61], Some(118)));
        // A new commit, one that never showed, the next that shows it, a late one and a heavy one.
        playing[10] = present(11, 8, at(10), on_time, 500_000);
        playing[20] = present(21, 9, at(20), None, 500_000);
        playing[21] = present(22, 9, at(21), on_time, 500_000);
        for i in (11..20).chain(22..120) {
            let commit = if i < 20 { 8 } else { 9 };
            let late = if i == 30 { Some(2 * STEP) } else { on_time };
            let gpu = if i == 40 { 20_000_000 } else { 500_000 };
            playing[i] = present(
                u32::try_from(i + 1).unwrap(),
                commit,
                at(u64::try_from(i).unwrap()),
                late,
                gpu,
            );
        }
        assert_eq!(sent(&playing), (vec![1, 11, 21, 22, 31, 41, 61], Some(113)));
        // A loop that stopped for half a second and plays again is not late for that.
        let paused: Vec<_> = [0, 1, 2, 32, 33]
            .iter()
            .zip(1u32..)
            .map(|(step, sequence)| present(sequence, 7, at(*step), on_time, 500_000))
            .collect();
        assert_eq!(sent(&paused), (vec![1], Some(4)));
        // One drawn offscreen for a hidden window has a shown time, but the next is the first anyone sees.
        let mut hidden: Vec<_> = (0..4u32)
            .map(|i| present(i + 1, 7, at(u64::from(i)), on_time, 500_000))
            .collect();
        Arc::get_mut(&mut hidden[0]).unwrap().header[1] = 128;
        assert_eq!(sent(&hidden), (vec![1, 2], Some(2)));
        // The first of a commit goes also when a later one of it came in first.
        let early = present(1, 7, at(0), on_time, 500_000);
        let later: Vec<_> = (1..4u32)
            .map(|i| present(i + 1, 7, at(u64::from(i)), on_time, 500_000))
            .collect();
        let mut w = windows();
        for present in later {
            w.stage_present(present);
        }
        w.advance(1, 0);
        w.stage_present(early);
        w.advance(2, 0);
        let logs = closed(&mut w);
        assert_eq!(logs[1][0]["presents_repeated"], 0);
        assert_eq!(logs[1][0]["presents_sent"], 1);
    }

    #[test]
    fn field_send_b_scroll_incident_points_to_present() {
        let mut w = windows();
        w.name(NameDelta::Page {
            id: 1,
            name: PageLabel::Named("Shown"),
        });
        w.name(NameDelta::Page {
            id: 2,
            name: PageLabel::Named("Later"),
        });
        for (page, shown) in [(1, 5_000_000_u32), (2, 25_000_000_u32)] {
            let mut frame = block(1000, page, 0, 0);
            frame[80..84].copy_from_slice(&shown.to_le_bytes());
            frame[8..16].copy_from_slice(&u64::from(page).to_le_bytes());
            frame[16..24].copy_from_slice(&u64::from(page).to_le_bytes());
            w.block(&frame, 0);
        }
        let mut header = [0; encode::PRESENT_BYTES];
        header[0] = 2;
        header[1] = 64;
        header[48..56].copy_from_slice(&20_000_000_u64.to_le_bytes());
        header[56..60].copy_from_slice(&9_u32.to_le_bytes());
        let mut gesture = gui::observe::ScrollGesture::default();
        gesture.first_input_seq = 41;
        gesture.latency_p95_us = 64_000;
        w.stage_present(Arc::new(Present {
            drawn: None,
            header,
            members: Vec::new(),
            interval_ns: 16_000_000,
            gesture: Some(gesture),
        }));
        w.presents_dropped = 3;
        w.gpu_times_lost = 2;
        w.close(Some(25_000_000), 0);
        let logs = &closed(&mut w)[0];
        assert_eq!(logs[0]["presents_dropped"], 3);
        assert_eq!(logs[0]["gpu_times_lost"], 2);
        assert_eq!(logs[0]["presents_sent"], 1);
        let incident = logs.iter().find(|l| l["kind"] == "incident").unwrap();
        assert_eq!(incident["incident.detector"], "input-latency");
        assert_eq!(incident["rules_version"], crate::incidents::RULES_VERSION);
        assert_eq!(incident["present_seq"], 9);
        assert_eq!(incident["input_seq"], 41);
        assert_eq!(incident["page"], "Shown");
        assert!(incident.get("frame").is_none());
        let (_, _, context) = w.rum_errors.pop().unwrap();
        assert_eq!(context["present_seq"], 9);
        assert_eq!(context["signature"], incident["incident.signature"]);
    }

    #[test]
    fn field_send_b_close_gesture_incident_has_no_present_sequence() {
        let mut w = windows();
        let mut frame = block(1000, 1, 0, 0);
        frame[2..4].copy_from_slice(&7_u16.to_le_bytes());
        frame[80..84].copy_from_slice(&5_000_000_u32.to_le_bytes());
        w.name(NameDelta::Page {
            id: 1,
            name: PageLabel::Named("Home"),
        });
        w.block(&frame, 0);
        let mut gesture = gui::observe::ScrollGesture::default();
        gesture.first_input_seq = 41;
        gesture.latency_p95_us = 64_000;
        assert!(gui::profile::Joiner::default().gesture(&gesture));
        w.close_gesture(&gesture, 20_000_000);
        w.close(Some(20_000_000), 0);
        let logs = &closed(&mut w)[0];
        let incident = logs
            .iter()
            .find(|log| {
                log.get("incident.detector")
                    .is_some_and(|detector| detector == "input-latency")
            })
            .unwrap();
        assert_eq!(incident["window"], 7);
        assert_eq!(incident["page"], "Home");
        assert_eq!(incident["input_seq"], 41);
        assert!(incident.get("present_seq").is_none());
        assert_eq!(logs[0]["presents_sent"], 0);
        let (_, _, context) = w.rum_errors.pop().unwrap();
        assert_eq!(context["input_seq"], 41);
        assert!(context.get("present_seq").is_none());
    }

    #[test]
    fn field_send_b_shutdown_names_have_a_finite_escaped_bound() {
        let mut w = windows();
        for id in 1..=600_u16 {
            let text = Box::leak(format!("{id}{}", "\u{0}".repeat(1000)).into_boxed_str());
            w.name(NameDelta::Page {
                id,
                name: PageLabel::Named(text),
            });
        }
        w.block(&block(1000, 1, 0, 0), 0);
        w.close(Some(2000), 0);
        let logs = &closed(&mut w)[0];
        let pages = logs
            .iter()
            .filter_map(|log| log.get("names"))
            .filter_map(|names| names["pages"].as_array())
            .map(Vec::len)
            .sum::<usize>();
        let bytes = logs.iter().map(encode::json_len).sum::<usize>();
        assert_eq!(pages, 600);
        assert!(bytes > window_bytes());
        let envelopes = logs.len().saturating_mul(512);
        assert!(
            bytes
                <= window_bytes()
                    .saturating_add(pages.saturating_mul(1552))
                    .saturating_add(envelopes)
        );
    }

    /// A names delta past the log ceiling goes on in further logs of the window: nothing is lost, every entry once.
    #[test]
    fn a_large_names_delta_spills_into_further_logs() {
        let mut w = windows();
        let long: &'static str = Box::leak("S".repeat(100).into_boxed_str());
        for id in 2..2_000u32 {
            let name = if id % 2 == 0 {
                SiteName::testing_engine(long)
            } else {
                let ty = std::any::TypeId::of::<u8>();
                SiteName::testing_body(ty, "demo::Card", Some(long), std::panic::Location::caller())
            };
            w.name(NameDelta::Site { id, parent: 0, name });
        }
        w.block(&block(1_000, 0, 0, 1), 0);
        w.close(Some(2_000), 0);
        let logs = &closed(&mut w)[0];
        let mut ids = Vec::new();
        for log in logs {
            assert!(
                encode::json_len(log) <= LOG_CEILING + 1_000,
                "{}",
                encode::json_len(log)
            );
            if let Some(sites) = log.get("names").and_then(|n| n["sites"].as_array()) {
                ids.extend(sites.iter().map(|s| s[0].as_u64().unwrap()));
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, (2..2_000u64).collect::<Vec<_>>());
        assert!(logs.len() > 2, "{} logs", logs.len());
    }

    /// A sites row is `[id, parent, name, kind, code, at]` (D395): two bodies with one display name at two call sites
    /// of one file share a kind and differ in code, two types at one call site differ in code, an engine site has no
    /// call site, and the kind path follows the kinds only.
    #[test]
    fn a_sites_row_carries_the_kind_the_code_and_the_call_site() {
        let here = std::panic::Location::caller();
        let there = {
            #[track_caller]
            fn at() -> &'static std::panic::Location<'static> {
                std::panic::Location::caller()
            }
            at()
        };
        let mut w = windows();
        let card = |at, ty| SiteName::testing_body(ty, "demo::Card", None, at);
        let (a, b) = (std::any::TypeId::of::<u8>(), std::any::TypeId::of::<u16>());
        for (id, parent, name) in [
            (1, 0, SiteName::testing_engine("app")),
            (2, 1, card(here, a)),
            (3, 1, card(there, a)),
            (4, 1, card(here, b)),
        ] {
            w.name(NameDelta::Site { id, parent, name });
        }
        let names = &w.names;
        assert_eq!(names.path(2), names.path(3));
        assert_eq!(
            names.kind_path(2),
            names.kind_path(3),
            "a call site is not part of a kind"
        );
        assert_ne!(names.kind_path(1), names.kind_path(2));
        w.block(&block(1_000, 0, 0, 1), 0);
        w.close(Some(2_000), 0);
        let logs = &closed(&mut w)[0];
        let rows: Vec<Value> = logs
            .iter()
            .filter_map(|log| log.get("names").and_then(|n| n["sites"].as_array()))
            .flatten()
            .cloned()
            .collect();
        let row = |id: u64| rows.iter().find(|r| r[0] == id).cloned().unwrap();
        assert_eq!(row(1)[2], "app");
        assert_eq!(row(1)[5], Value::Null, "an engine site has no call site");
        assert_eq!(row(2)[2], "Card");
        assert_eq!(row(2)[3], row(3)[3], "one body type and label is one kind");
        assert_ne!(row(2)[4], row(3)[4], "two call sites are two codes");
        assert_ne!(row(2)[4], row(4)[4], "two types at one call site are two codes");
        let at = row(2)[5].as_str().unwrap().to_owned();
        assert!(at.ends_with(&format!(":{}:{}", here.line(), here.column())), "{at}");
        assert!(row(2)[3].as_str().is_some_and(|k| k.len() == 16));
    }
}
