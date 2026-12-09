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
//! one baseline frame a second, then the rest; what does not fit is counted as `frames_unsent`. Perf incidents (§5)
//! are FIELD-SEND-B's: a record with a detector bit is seen in [`Windows::block`], where they hook in.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use gui::profile::{Feed, NameDelta, PageLabel, SignalName, WindowProfile};
use serde_json::{Map, Value, json};

use crate::encode::{self, Head, JANK, UI_FIELDS};
use crate::volume::{
    FRAMES_LOG_TARGET, LATENCY_BUDGET_US, LOG_CEILING, LONG_TASK, MAX_HELD_BYTES, NAME_BYTES, PROFILE_SHARE, WINDOW_NS,
    window_bytes,
};
use crate::worker::{Counters, base};

/// Values kept per page and field for the spreads; past them a window's spreads are of its first frames.
const SPREAD_VALUES: usize = 8192;
/// The page id that names no page, and the one of `<other>` (§4.4).
const PAGE_NONE: u16 = 0;
const PAGE_OTHER: u16 = 0xFFFF;
/// Site 0 is the root (§4.4).
const ROOT_SITE: u32 = 0;
/// What a window log takes after its names: `frames_sent`, `frames_unsent` and the `dropped.*` counts.
const WINDOW_TAIL: usize = 400;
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
                micros(head.ui_ns()),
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

/// The interners' tables, as the deltas built them, and what is not sent yet (§4.4).
#[derive(Default)]
struct Names {
    sites: HashMap<u32, (u32, &'static str)>,
    pages: HashMap<u16, PageLabel>,
    sites_new: Vec<(u32, u32, &'static str)>,
    names_new: Vec<(u32, String)>,
    pages_new: Vec<u16>,
}

impl Names {
    fn take(&mut self, delta: NameDelta) {
        match delta {
            NameDelta::Site { id, parent, name } => {
                self.sites.insert(id, (parent, name));
                self.sites_new.push((id, parent, name));
            }
            NameDelta::Signal { id, name } => {
                let text = match name {
                    SignalName::Label(label) => label.to_owned(),
                    SignalName::At(at) => format!("{}:{}:{}", at.file(), at.line(), at.column()),
                    _ => format!("signal#{id}"),
                };
                self.names_new.push((id, text));
            }
            NameDelta::Page { id, name } => {
                self.pages.insert(id, name);
                self.pages_new.push(id);
            }
            _ => {}
        }
    }

    /// A site's path, its parent chain to the root joined by `>`, as the investigator writes it.
    fn path(&self, site: u32) -> String {
        let mut parts = Vec::new();
        let mut at = site;
        while at != ROOT_SITE && parts.len() < 256 {
            let Some((parent, name)) = self.sites.get(&at) else {
                parts.push(format!("site#{at}"));
                break;
            };
            parts.push((*name).to_owned());
            at = *parent;
        }
        parts.reverse();
        parts.join(">")
    }

    /// A page's name as sent: cut to [`NAME_BYTES`].
    fn page(&self, id: u16) -> String {
        clip(self.page_name(id)).0
    }

    /// A page's name: what the app set, or the path of the panel that names it.
    fn page_name(&self, id: u16) -> String {
        match (id, self.pages.get(&id)) {
            (PAGE_NONE, _) => "-".to_owned(),
            (PAGE_OTHER, _) => "<other>".to_owned(),
            (_, Some(PageLabel::Named(name))) => (*name).to_owned(),
            (_, Some(PageLabel::Site(site))) => self.path(*site),
            _ => format!("page#{id}"),
        }
    }

    fn pending(&self) -> bool {
        !(self.sites_new.is_empty() && self.names_new.is_empty() && self.pages_new.is_empty())
    }

    /// The delta not sent yet, within about `share` bytes (at least one entry when any wait), and how many of its
    /// names were cut to [`NAME_BYTES`]: pages first, then sites, then signal names. What does not fit stays for the
    /// next log.
    fn delta(&mut self, share: usize) -> (Value, u64) {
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
        let mut keep_pages = Vec::new();
        for id in std::mem::take(&mut self.pages_new) {
            let (text, was) = clip(self.page_name(id));
            let entry = json!([id, text]);
            if keep_pages.is_empty() && fits(&entry, taken > 0, was) {
                pages.push(entry);
                taken = taken.saturating_add(1);
            } else {
                keep_pages.push(id);
            }
        }
        self.pages_new = keep_pages;
        let mut sites = Vec::new();
        let mut keep_sites = Vec::new();
        for (id, parent, name) in std::mem::take(&mut self.sites_new) {
            let (text, was) = clip(name.to_owned());
            let entry = json!([id, parent, text]);
            if keep_sites.is_empty() && fits(&entry, taken > 0, was) {
                sites.push(entry);
                taken = taken.saturating_add(1);
            } else {
                keep_sites.push((id, parent, name));
            }
        }
        self.sites_new = keep_sites;
        let mut names = Vec::new();
        let mut keep_names = Vec::new();
        for (id, text) in std::mem::take(&mut self.names_new) {
            let (sent, was) = clip(text.clone());
            let entry = json!([id, sent]);
            if keep_names.is_empty() && fits(&entry, taken > 0, was) {
                names.push(entry);
                taken = taken.saturating_add(1);
            } else {
                keep_names.push((id, text));
            }
        }
        self.names_new = keep_names;
        (json!({ "sites": sites, "names": names, "pages": pages }), cut)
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
        }
    }

    /// Hold `block` for the frames logs. A frame of any interest is always held; a plain one only while the window
    /// holds less than [`MAX_HELD_BYTES`] (the volume share would leave it out anyway).
    fn hold(&mut self, rank: Rank, t0_ns: u64, block: &[u8]) {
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
}

/// The windows of one session's records.
pub(crate) struct Windows {
    profile: WindowProfile,
    names: Names,
    open: Option<Open>,
    /// The second whose baseline frame was taken.
    second: Option<u64>,
    /// The pool's drop count at the last close.
    dropped_seen: u64,
    mono0_epoch_ms: u64,
    counters: Arc<Counters>,
    /// The bytes the worker's decoration adds to every log, charged to the window's share.
    decoration: usize,
    /// What closed and waits to be handed on.
    ready: Vec<Closed>,
    /// RUM long tasks seen: when (epoch ms) and how long.
    long_tasks: Vec<(u64, Duration)>,
}

impl Windows {
    /// `decoration`: the bytes the worker adds to every log (its app and session keys).
    pub(crate) fn new(mono0_epoch_ms: u64, counters: Arc<Counters>, decoration: usize) -> Self {
        Self {
            profile: WindowProfile::new(),
            names: Names::default(),
            open: None,
            second: None,
            dropped_seen: 0,
            mono0_epoch_ms,
            counters,
            decoration,
            ready: Vec::new(),
            long_tasks: Vec::new(),
        }
    }

    pub(crate) fn name(&mut self, delta: NameDelta) {
        self.names.take(delta);
    }

    /// Fold one frame's block in; a frame of a later window closes the open one first. `dropped` is the pool's
    /// drop count so far.
    pub(crate) fn block(&mut self, block: &[u8], dropped: u64) {
        let Some(head) = Head::read(block) else {
            self.counters.unreadable();
            return;
        };
        let index = head.t0_ns.checked_div(WINDOW_NS).unwrap_or(0);
        // A frame never reopens a window: one that started a moment before the open window's start (`t0` is the
        // later of the grant and the first invalidation) is the open window's.
        if self.open.as_ref().is_some_and(|o| index > o.index) {
            self.close(None, dropped);
        }
        let open = self.open.get_or_insert_with(|| Open::new(index));
        open.frames = open.frames.saturating_add(1);
        open.last_t0_ns = open.last_t0_ns.max(head.t0_ns);
        if !self.profile.add(block) {
            self.counters.unreadable();
        }
        open.pages.entry(head.page).or_default().add(&head, block);
        // FIELD-SEND-B: a record with a detector bit is where a perf incident (§5) is built.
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
        let took = Duration::from_nanos(head.ui_ns().saturating_add(u64::from(head.render_ns)));
        if took >= LONG_TASK {
            let at = self
                .mono0_epoch_ms
                .saturating_add(head.t0_ns.checked_div(1_000_000).unwrap_or(0));
            self.long_tasks.push((at, took));
        }
    }

    /// Close the open window, if any: `end_ns` is where the session's time stands when it closes because frames
    /// stopped (the UI side went away), `None` when a later window started.
    pub(crate) fn close(&mut self, end_ns: Option<u64>, dropped: u64) {
        let Some(open) = self.open.take() else { return };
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
            .saturating_add(self.counters.take_frames_dropped());
        self.dropped_seen = dropped;
        let mut window = base("window", "window profile");
        window.insert("window_index".to_owned(), Value::from(open.index));
        window.insert("t0_ns".to_owned(), Value::from(t0));
        window.insert("dur_ns".to_owned(), Value::from(dur));
        window.insert("frames".to_owned(), Value::from(open.frames));
        window.insert("frames_dropped".to_owned(), Value::from(frames_dropped));
        window.insert("profile_folded".to_owned(), Value::from(folded));
        window.insert("pages".to_owned(), Value::Object(pages));
        window.insert("profile".to_owned(), Value::from(encode::blob(&profile)));
        let usage = gui::process::usage();
        window.insert("resident_bytes".to_owned(), Value::from(usage.resident));
        window.insert(
            "cpu_us".to_owned(),
            usage
                .cpu
                .map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
                .into(),
        );
        // The window's share of the active minute (D310), every log charged with the worker's decoration; a frame's
        // size is an estimate until its log is deflated, so a 1/32 margin keeps the window within it. Names come
        // before frames (X6): they are needed to decode, so frames give way to them.
        let share = window_bytes();
        let budget = share.saturating_sub(share.checked_div(32).unwrap_or(0));
        let own = encode::json_len(&window)
            .saturating_add(self.decoration)
            .saturating_add(WINDOW_TAIL);
        let mut left = budget.saturating_sub(own);
        let (names, cut) = self.names.delta(LOG_CEILING.saturating_sub(own).min(left));
        left = left.saturating_sub(json_bytes(&names));
        window.insert("names".to_owned(), names);
        if cut > 0 {
            window.insert("names_cut".to_owned(), Value::from(cut));
        }
        let mut logs = vec![window];
        // Names past the window log go on in `frames` logs with no record, which the investigator merges like any
        // delta, as far as the share goes; the rest wait for the next window's share. The last window sends them all.
        let last = end_ns.is_some();
        let spill_keys = encode::json_len(&frames_log(open.index, &[])).saturating_add(self.decoration);
        while self.names.pending() {
            let room = if last {
                LOG_CEILING
            } else {
                left.saturating_sub(spill_keys).min(LOG_CEILING)
            };
            if !last && room < MIN_NAMES_ROOM {
                break;
            }
            let mut spill = frames_log(open.index, &[]);
            let (names, cut) = self.names.delta(room);
            spill.insert("names".to_owned(), names);
            if cut > 0 {
                spill.insert("names_cut".to_owned(), Value::from(cut));
            }
            left = left.saturating_sub(encode::json_len(&spill).saturating_add(self.decoration));
            logs.push(spill);
        }
        let chosen = choose(&open, left, spill_keys);
        logs.extend(chosen.logs);
        let unsent = chosen.unsent.saturating_add(open.unsent);
        if let Some(window) = logs.first_mut() {
            window.insert("frames_sent".to_owned(), Value::from(chosen.sent));
            window.insert("frames_unsent".to_owned(), Value::from(unsent));
            for (key, counter) in self.counters.taken() {
                window.insert(format!("dropped.{key}"), Value::from(counter));
            }
        }
        self.ready.push(Closed { logs });
    }

    /// What closed since the last call, and the long tasks seen.
    pub(crate) fn take(&mut self) -> (Vec<Closed>, Vec<(u64, Duration)>) {
        (std::mem::take(&mut self.ready), std::mem::take(&mut self.long_tasks))
    }
}

/// A `frames` log of window `index` holding `blocks`.
fn frames_log(index: u64, blocks: &[&[u8]]) -> Map<String, Value> {
    let mut log = base("frames", "frame records");
    log.insert("window_index".to_owned(), Value::from(index));
    log.insert(
        "frames".to_owned(),
        Value::from(u64::try_from(blocks.len()).unwrap_or(u64::MAX)),
    );
    // Present records (§4.3) join here once FIELD-PRESENT writes them.
    log.insert(
        "blob".to_owned(),
        Value::from(encode::blob(&encode::frames_blob(blocks, &[]))),
    );
    log
}

/// A window's `frames` logs and what they left out.
struct Chosen {
    logs: Vec<Map<String, Value>>,
    sent: u64,
    unsent: u64,
}

/// The base64 length of `n` bytes.
fn base64_len(n: usize) -> usize {
    n.div_ceil(3).saturating_mul(4)
}

/// The `frames` logs of a window's held frames, most interesting first, within `budget` bytes, each log near
/// [`FRAMES_LOG_TARGET`] and charged `per_log` bytes besides its blob (its keys and the decoration).
///
/// A frame's size is estimated as its block deflated alone, scaled by what the logs finished so far actually took
/// against their estimate (deflate over a log's many alike records does better than over one): each block is
/// deflated once, and each log once.
fn choose(open: &Open, budget: usize, per_log: usize) -> Chosen {
    let mut order: Vec<&Kept> = open.kept.iter().collect();
    order.sort_by_key(|k| (k.rank, k.t0_ns));
    let block = |k: &Kept| open.held.get(k.start..k.end).unwrap_or(&[]);
    let mut chosen = Chosen {
        logs: Vec::new(),
        sent: 0,
        unsent: 0,
    };
    let mut current: Vec<&[u8]> = Vec::new();
    // The current log's estimate (scaled), and its raw estimate.
    let (mut estimate, mut raw) = (0usize, 0usize);
    // Actual and raw estimates of the finished logs: the scale.
    let (mut actual_all, mut raw_all) = (0usize, 0usize);
    let mut spent = 0usize;
    let mut finish = |current: &mut Vec<&[u8]>, raw: usize, logs: &mut Vec<Map<String, Value>>| {
        let log = frames_log(open.index, current);
        let bytes = encode::json_len(&log);
        actual_all = actual_all.saturating_add(bytes);
        raw_all = raw_all.saturating_add(raw).saturating_add(per_log);
        logs.push(log);
        current.clear();
        (bytes, actual_all, raw_all)
    };
    let mut scale = (1usize, 1usize);
    for k in order {
        let b = block(k);
        let alone = base64_len(encode::zlib(b).len());
        let scaled = alone.saturating_mul(scale.0).checked_div(scale.1).unwrap_or(alone);
        if !current.is_empty() && estimate.saturating_add(scaled).saturating_add(per_log) > FRAMES_LOG_TARGET {
            let (bytes, actual, raws) = finish(&mut current, raw, &mut chosen.logs);
            spent = spent.saturating_add(bytes);
            scale = (actual.max(1), raws.max(1));
            estimate = 0;
            raw = 0;
        }
        let after = spent
            .saturating_add(estimate)
            .saturating_add(scaled)
            .saturating_add(per_log);
        // No frame past the share, the first included (X6): the names before it may have taken it all.
        if after > budget {
            chosen.unsent = chosen.unsent.saturating_add(1);
            continue;
        }
        current.push(b);
        estimate = estimate.saturating_add(scaled);
        raw = raw.saturating_add(alone);
        chosen.sent = chosen.sent.saturating_add(1);
    }
    if !current.is_empty() {
        finish(&mut current, raw, &mut chosen.logs);
    }
    chosen
}

/// The worker's side of the engine's record pool: the feed it waits on and the windows it folds the blocks into.
pub(crate) struct Collector {
    feed: Feed,
    windows: Windows,
    /// The blocks of one drain, and where each ends: the pool's blocks go back to it as they are copied.
    staged: Vec<u8>,
    ends: Vec<usize>,
}

impl Collector {
    pub(crate) fn new(feed: Feed, windows: Windows) -> Self {
        Self {
            feed,
            windows,
            staged: Vec::new(),
            ends: Vec::new(),
        }
    }

    /// Wait until the UI side or a [`gui::profile::FeedWaker`] wakes the worker (D311): with no timer when `timeout`
    /// is `None`, else at most once for `timeout` (D313: only while the worker holds what must go by a deadline).
    pub(crate) fn wait(&self, timeout: Option<Duration>) {
        // `false` is a timeout, an early return, or the UI side gone with its last wake taken: the caller's
        // deadline and the drain after it tell which.
        let _ = match timeout {
            Some(timeout) => self.feed.wait_timeout(timeout),
            None => self.feed.wait(),
        };
    }

    /// Fold in what the pool holds: `true` once the UI side is gone and its last window closed.
    pub(crate) fn drain(&mut self) -> bool {
        // Seen before the drain, so the drain after it takes every block written.
        let closed = self.feed.is_closed();
        self.staged.clear();
        self.ends.clear();
        let (staged, ends) = (&mut self.staged, &mut self.ends);
        self.feed.drain(|block| {
            staged.extend_from_slice(block);
            ends.push(staged.len());
        });
        // After the blocks: every name a drained block holds was sent before it.
        let windows = &mut self.windows;
        self.feed.names(|delta| windows.name(delta));
        let dropped = self.feed.dropped();
        let mut start = 0usize;
        for end in &self.ends {
            if let Some(block) = self.staged.get(start..*end) {
                self.windows.block(block, dropped);
            }
            start = *end;
        }
        if closed {
            self.close();
        }
        closed
    }

    /// Telemetry stops while the UI side may still draw: what it wrote is folded in and the open window closed.
    pub(crate) fn stop(&mut self) {
        if !self.drain() {
            self.close();
        }
    }

    fn close(&mut self) {
        let dropped = self.feed.dropped();
        self.windows
            .close(Some(gui::clock::nanos(std::time::Instant::now())), dropped);
    }

    /// What closed since the last call, and the long tasks seen.
    pub(crate) fn take(&mut self) -> (Vec<Closed>, Vec<(u64, Duration)>) {
        self.windows.take()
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

    fn unbase64(text: &str) -> Vec<u8> {
        let digits: Vec<u32> = text
            .bytes()
            .filter(|c| *c != b'=')
            .map(|c| match c {
                b'A'..=b'Z' => u32::from(c.wrapping_sub(b'A')),
                b'a'..=b'z' => u32::from(c.wrapping_sub(b'a')).wrapping_add(26),
                b'0'..=b'9' => u32::from(c.wrapping_sub(b'0')).wrapping_add(52),
                b'+' => 62,
                _ => 63,
            })
            .collect();
        let mut out = Vec::new();
        for chunk in digits.chunks(4) {
            let word = chunk
                .iter()
                .zip([18u32, 12, 6, 0])
                .fold(0u32, |w, (d, s)| w | d.wrapping_shl(s));
            out.extend(word.to_be_bytes().iter().skip(1).take(chunk.len().saturating_sub(1)));
        }
        out
    }

    fn windows() -> Windows {
        Windows::new(1_000, Arc::new(Counters::default()), 200)
    }

    fn closed(w: &mut Windows) -> Vec<Vec<Map<String, Value>>> {
        w.take().0.into_iter().map(|c| c.logs).collect()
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
        for f in &frames {
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&unbase64(f["blob"].as_str().unwrap())).unwrap();
            let mut at = 1;
            let n = encode::get_varint(&raw, &mut at).unwrap();
            for _ in 0..n {
                missed_sent += u64::from(u16::from_le_bytes([raw[at + 96], raw[at + 97]]));
                let entries = usize::from(u16::from_le_bytes([raw[at + 386], raw[at + 387]]));
                at += encode::RECORD_BYTES + 8 + entries * 28;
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

    /// A names delta past the log ceiling goes on in further logs of the window: nothing is lost, every entry once.
    #[test]
    fn a_large_names_delta_spills_into_further_logs() {
        let mut w = windows();
        let long: &'static str = Box::leak("S".repeat(100).into_boxed_str());
        for id in 2..2_000u32 {
            w.name(NameDelta::Site {
                id,
                parent: 0,
                name: long,
            });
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
}
