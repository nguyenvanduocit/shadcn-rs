//! The owner of the feed, windows and spool, with a separate blocking HTTP transport (ADR-0051 §7, D322).
//!
//! Every log is written to the spool before it is sent and deleted once the intake answers 2xx; what is left goes
//! out with the next send, or the next run. Requests hold at most [`BATCH_BYTES`] of uncompressed JSON and
//! [`BATCH_LOGS`] logs, and go `Content-Encoding: deflate`. No log leaves at or over the hard stop.
//!
//! It is also the thread that drains the engine's record pool (D311): while a window's pool is open it waits on the
//! pool's feed, woken by the UI side (at most 4 times an active second, never while idle: D300) or, through the
//! feed's waker, by an app event or the stop; an input is not woken for, as the frame it causes wakes the feed.
//! With no pool open it waits on its queue. Between wakes it blocks with no timer, but for one: RUM events and app
//! events go at most the config's interval after the first of them, the wait on the pool or the queue bounded by
//! what is left of it while they are held (D313). A failed send arms no timer; it is tried again at the next wake,
//! or the next run.

pub(crate) mod join;

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use ureq::unversioned::transport::DefaultConnector;

use crate::encode::{self, hard_stop};
use crate::incidents::Incidents;
use crate::rum::{Request, Rum, SOURCE, uuid};
use crate::spool::{Claim, Kind, Spool};
use crate::volume::{BATCH_BYTES, BATCH_LOGS};
use crate::wall::{Sample, Wall};
use crate::window::{Closed, Collector, Def, SharedLedger, Windows};
use crate::{Config, Delivery, epoch_millis};

/// The most one request may take, its answer included. Generous, as a request cut off is sent again from its start: a
/// batch the link cannot carry within it never arrives. It holds up only the next send, never the owner or a stop.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);
/// The wire version the session log names (ADR-0051's shapes; 1 was the summed `frames` log; 4, a sites row is
/// `[id, parent, name, kind, code, at]`, D392).
const WIRE_VERSION: u64 = 4;

/// What was dropped or cut on the way out, counted until a window log reports it (`dropped.<key>`).
///
/// Conservation (r1 review, C1): a count leaves here only in the window log that carries it, and comes back when that
/// log is gone for good (the daily cap, the spool, a refusal, the hard stop: [`Counters::lose`]), so the next window
/// carries it; what a stopping worker still holds is kept in the spool's `carry` file for the next run.
#[derive(Debug, Default)]
pub(crate) struct Counters {
    /// Logs dropped from a full spool, or half written by a crash.
    spool: AtomicU64,
    /// Logs cut to the hard stop, or dropped for passing it.
    cut: AtomicU64,
    /// Messages lost to a full queue (inputs, events).
    messages: AtomicU64,
    /// Logs past the daily cap, and the frames they held (each frame once: a window refused counts its total).
    volume: AtomicU64,
    volume_frames: AtomicU64,
    /// Logs the intake refused for good (400, 413), with the rest of a window refused with its window log.
    rejected: AtomicU64,
    /// Frames of window and frames logs lost otherwise (the spool, a refusal, the hard stop), each once.
    lost_frames: AtomicU64,
    /// Records that did not decode.
    unreadable: AtomicU64,
    /// Frames the engine's pool had no room for, given back by a lost window log (`frames_dropped`).
    frames_dropped: AtomicU64,
    presents_dropped: AtomicU64,
    gpu_times_lost: AtomicU64,
    lost_presents: AtomicU64,
    rum: AtomicU64,
    scroll_targets: AtomicU64,
    /// Distinct definitions still unadmitted at close, an upper bound on unresolved referenced IDs.
    pending_names: AtomicU64,
}

/// The `dropped.<key>` counts, in the order a window log carries them.
const DROPPED: [&str; 12] = [
    "spool",
    "cut",
    "messages",
    "volume",
    "volume_frames",
    "rejected",
    "lost_frames",
    "unreadable",
    "lost_presents",
    "rum",
    "scroll_targets",
    "pending_names",
];
const FEED_LOSSES: [&str; 3] = ["frames_dropped", "presents_dropped", "gpu_times_lost"];

/// Why logs were lost: the count of logs, and the count of their frames, they go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    Volume,
    Spool,
    Rejected,
    Cut,
}

impl Counters {
    fn counter(&self, key: &str) -> Option<&AtomicU64> {
        Some(match key {
            "spool" => &self.spool,
            "cut" => &self.cut,
            "messages" => &self.messages,
            "volume" => &self.volume,
            "volume_frames" => &self.volume_frames,
            "rejected" => &self.rejected,
            "lost_frames" => &self.lost_frames,
            "unreadable" => &self.unreadable,
            "frames_dropped" => &self.frames_dropped,
            "presents_dropped" => &self.presents_dropped,
            "gpu_times_lost" => &self.gpu_times_lost,
            "lost_presents" => &self.lost_presents,
            "rum" => &self.rum,
            "scroll_targets" => &self.scroll_targets,
            "pending_names" => &self.pending_names,
            _ => return None,
        })
    }

    pub(crate) fn add(&self, key: &str, n: u64) {
        if let Some(c) = self.counter(key) {
            c.fetch_add(n, Ordering::Relaxed);
        }
    }

    pub(crate) fn message_dropped(&self) {
        self.messages.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn unreadable(&self) {
        self.unreadable.fetch_add(1, Ordering::Relaxed);
    }

    /// Every `dropped.*` count, reset: a window log carries them.
    pub(crate) fn taken(&self) -> impl Iterator<Item = (&'static str, u64)> {
        DROPPED.into_iter().map(|key| (key, self.take_count(key)))
    }

    /// The pool's dropped frames a lost window log gave back, reset.
    pub(crate) fn take_count(&self, key: &str) -> u64 {
        self.counter(key).map_or(0, |c| c.swap(0, Ordering::Relaxed))
    }

    /// Give back the counts `log` carried: it is gone for good, so the next window carries them.
    fn give_back(&self, log: &Map<String, Value>) {
        for key in DROPPED {
            self.add(
                key,
                log.get(&format!("dropped.{key}")).and_then(Value::as_u64).unwrap_or(0),
            );
        }
        for key in FEED_LOSSES {
            self.add(key, log.get(key).and_then(Value::as_u64).unwrap_or(0));
        }
    }

    /// `lines`, logs of one group, are gone for good: count them under `loss`, give back the counts a window log
    /// among them carried, and count the frames each accounted for, once: a window log its `frames_unsent`, a frames
    /// log its records. A window's frames are its unsent ones and those of its frames logs, so a window lost whole
    /// counts its total, and one whose frames logs were lost (or arrived) apart from it counts nothing twice.
    pub(crate) fn lose(&self, lines: &[String], loss: Loss) {
        let (logs_key, frames_key) = match loss {
            Loss::Volume => ("volume", "volume_frames"),
            Loss::Spool => ("spool", "lost_frames"),
            Loss::Rejected => ("rejected", "lost_frames"),
            Loss::Cut => ("cut", "lost_frames"),
        };
        for line in lines {
            let Ok(log) = serde_json::from_str::<Map<String, Value>>(line) else {
                self.add(logs_key, 1);
                continue;
            };
            if log.contains_key("application") && log.contains_key("type") {
                self.add("rum", 1);
                continue;
            }
            self.add(logs_key, 1);
            let count = |key: &str| log.get(key).and_then(Value::as_u64).unwrap_or(0);
            match log.get("kind").and_then(Value::as_str) {
                Some("window") => {
                    self.give_back(&log);
                    self.add(frames_key, count("frames_unsent"));
                    self.add("lost_presents", count("presents_unsent"));
                }
                Some("frames") => {
                    self.add(frames_key, count("frames"));
                    self.add("lost_presents", count("presents"));
                }
                _ => {}
            }
        }
    }

    /// Every count as `key count` lines, reset: what a stopping worker keeps for the next run.
    pub(crate) fn carry(&self) -> String {
        let mut lines = Vec::new();
        for key in DROPPED.into_iter().chain(FEED_LOSSES) {
            let n = self.counter(key).map_or(0, |c| c.swap(0, Ordering::Relaxed));
            if n > 0 {
                lines.push(format!("{key} {n}\n"));
            }
        }
        lines.concat()
    }
}

/// Roll a durable carry file into the window before the spool publishes that group.
pub(crate) fn with_carry(window: &str, carry: &str) -> Option<String> {
    let mut log = serde_json::from_str::<Map<String, Value>>(window).ok()?;
    if log.get("kind")?.as_str()? != "window" {
        return None;
    }
    for line in carry.lines() {
        let (key, value) = line.split_once(' ')?;
        let field = if DROPPED.contains(&key) {
            format!("dropped.{key}")
        } else if FEED_LOSSES.contains(&key) {
            key.to_owned()
        } else {
            return None;
        };
        let total = log
            .get(&field)
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .saturating_add(value.parse::<u64>().ok()?);
        log.insert(field, total.into());
    }
    let line = serde_json::to_string(&log).ok()?;
    (line.len() < crate::volume::HARD_STOP).then_some(line)
}

/// What an app event or log carries besides its name.
enum Attributes {
    /// Text pairs, copied into one allocation on the calling thread; the worker builds the JSON map.
    Text(Vec<u8>),
    /// Values of the caller's own.
    Values(Map<String, Value>),
}

/// An app's event ([`crate::Events::event`]) or log ([`crate::Events::log`]), dated when it was queued.
pub(crate) struct AppEvent {
    kind: &'static str,
    status: &'static str,
    message: std::borrow::Cow<'static, str>,
    date: u64,
    attributes: Attributes,
    // A queued event can still be discarded if the receiver ends after Stop.
    pending: Option<Arc<Counters>>,
}

impl AppEvent {
    pub(crate) fn new(name: &'static str, attributes: &[(&str, &str)], counters: &Arc<Counters>) -> Self {
        let capacity = attributes.iter().fold(0usize, |n, (k, v)| {
            n.saturating_add(k.len()).saturating_add(v.len()).saturating_add(20)
        });
        let mut bytes = Vec::with_capacity(capacity);
        for (k, v) in attributes {
            for field in [k, v] {
                encode::put_varint(&mut bytes, u64::try_from(field.len()).unwrap_or(u64::MAX));
                bytes.extend_from_slice(field.as_bytes());
            }
        }
        Self {
            kind: "event",
            status: "info",
            message: name.into(),
            date: epoch_millis(),
            attributes: Attributes::Text(bytes),
            pending: Some(Arc::clone(counters)),
        }
    }

    pub(crate) fn with_values(
        status: &'static str,
        message: String,
        values: Map<String, Value>,
        counters: &Arc<Counters>,
    ) -> Self {
        Self {
            kind: "log",
            status,
            message: message.into(),
            date: epoch_millis(),
            attributes: Attributes::Values(values),
            pending: Some(Arc::clone(counters)),
        }
    }

    fn log(mut self) -> Option<Map<String, Value>> {
        let mut log = base(self.kind, &self.message);
        log.insert("status".to_owned(), self.status.into());
        log.insert("date".to_owned(), self.date.into());
        match std::mem::replace(&mut self.attributes, Attributes::Values(Map::new())) {
            Attributes::Values(values) => {
                log.extend(values.into_iter().map(|(key, value)| (format!("app.{key}"), value)));
            }
            Attributes::Text(bytes) => {
                let mut at = 0usize;
                while at < bytes.len() {
                    let mut field = || {
                        let len = usize::try_from(encode::get_varint(&bytes, &mut at)?).ok()?;
                        let end = at.checked_add(len)?;
                        let text = std::str::from_utf8(bytes.get(at..end)?).ok()?;
                        at = end;
                        Some(text)
                    };
                    log.insert(format!("app.{}", field()?), field()?.into());
                }
            }
        }
        self.pending.take();
        Some(log)
    }
}

impl Drop for AppEvent {
    fn drop(&mut self) {
        if let Some(counters) = &self.pending {
            counters.message_dropped();
        }
    }
}

pub(crate) enum Message {
    /// Where the field recorder writes.
    Directory(PathBuf),
    Event(AppEvent),
    /// What the user did, and when.
    Input(u64, bool, gui::observe::InputSeen),
    /// The window's record pool: the worker waits on it from now on.
    Feed(gui::profile::Feed),
    Answered,
    Stop,
}

pub(crate) fn base(kind: &str, message: &str) -> Map<String, Value> {
    let mut log = Map::new();
    log.insert("message".to_owned(), message.into());
    log.insert("kind".to_owned(), kind.into());
    log.insert("status".to_owned(), "info".into());
    log.insert("date".to_owned(), epoch_millis().into());
    log
}

/// The keys every log carries besides its own: the app and session it is of, and Datadog's source and tags.
pub(crate) fn decorate(app: &gui::field::App, session: &str, mut log: Map<String, Value>) -> Map<String, Value> {
    log.insert("ddsource".to_owned(), "gui".into());
    log.insert("service".to_owned(), app.name.into());
    log.insert("version".to_owned(), app.version.into());
    log.insert("commit".to_owned(), app.commit.into());
    log.insert("session_id".to_owned(), session.into());
    // `simulator`: an iOS Simulator build runs on the Mac's CPU and GPU at the Simulator's frame pacing, so its frames
    // say nothing of a device's; every log carries it so a query can keep the two apart.
    log.insert(
        "ddtags".to_owned(),
        format!(
            "env:field,version:{},os:{},arch:{},simulator:{}",
            app.version,
            std::env::consts::OS,
            std::env::consts::ARCH,
            cfg!(target_env = "sim")
        )
        .into(),
    );
    log
}

/// What became of a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// 2xx.
    Sent,
    /// Refused for good (400, 413): resending cannot help.
    Rejected,
    /// An HTTP answer worth another try (5xx, 403, 408, 429).
    Retry,
    /// The client received no HTTP answer. The receiver may already have stored the request.
    Unanswered,
}

/// What [`Worker::pair_views`] did to the rest of a RUM group: the views it snapshotted again, the actions it held back.
#[derive(Default)]
struct Paired {
    views: BTreeSet<String>,
    held_back: u64,
}

/// A single spooled group, claimed until its answer is applied or the owner exits.
struct Flight {
    id: String,
    claim: Option<Claim>,
    lines: Arc<[String]>,
    range: std::ops::Range<usize>,
    rum: bool,
}

struct Post {
    id: String,
    groups: Vec<(Arc<[String]>, std::ops::Range<usize>)>,
    rum: bool,
    notify: Option<Arc<crate::Running>>,
}

struct Answer {
    id: String,
    outcome: Outcome,
}

pub(crate) struct Transport {
    requests: std::sync::mpsc::Sender<Post>,
    answers: Receiver<Answer>,
}

impl Transport {
    pub(crate) fn new(config: &Config) -> std::io::Result<Self> {
        let (requests, posts) = std::sync::mpsc::channel::<Post>();
        let (answers, received) = std::sync::mpsc::channel();
        let endpoint = config.endpoint.clone();
        let mut on_delivery = config.on_delivery.clone();
        let logs_token = config.token.clone();
        let rum_token = config.rum_token.clone().unwrap_or_else(|| logs_token.clone());
        // Dropping the owner disconnects both channels. A POST still underway can finish
        // on its own, without retaining a spool claim or mutating any install state.
        std::thread::Builder::new()
            .name("telemetry POST".into())
            .spawn(move || {
                let config = ureq::Agent::config_builder().timeout_global(Some(SEND_TIMEOUT)).build();
                let agent = ureq::Agent::with_parts(
                    config,
                    DefaultConnector::default(),
                    crate::dial::FirstToAnswer::default(),
                );
                let mut failing: Option<Instant> = None;
                for Post {
                    id,
                    groups,
                    rum,
                    notify,
                } in posts
                {
                    let lines = groups
                        .iter()
                        .flat_map(|(lines, range)| lines.get(range.clone()).unwrap_or_default());
                    let request = if rum {
                        let mut body = Vec::new();
                        for line in lines {
                            body.extend_from_slice(line.as_bytes());
                            body.push(b'\n');
                        }
                        Request {
                            path: "rum",
                            content_type: "text/plain;charset=UTF-8",
                            encoding: None,
                            body,
                        }
                    } else {
                        let mut body = vec![b'['];
                        for (index, line) in lines.enumerate() {
                            if index > 0 {
                                body.push(b',');
                            }
                            body.extend_from_slice(line.as_bytes());
                        }
                        body.push(b']');
                        Request {
                            path: "logs",
                            content_type: "application/json",
                            encoding: Some("deflate"),
                            body: encode::zlib(&body),
                        }
                    };
                    let token = if request.path == "rum" { &rum_token } else { &logs_token };
                    let (outcome, why) = post(&agent, &endpoint, token, request);
                    let change = match (outcome, failing) {
                        (Outcome::Sent, Some(since)) => {
                            failing = None;
                            Some(Delivery::Resumed(since.elapsed()))
                        }
                        (Outcome::Sent, None) => None,
                        _ => {
                            failing.get_or_insert_with(Instant::now);
                            Some(Delivery::Failing(why))
                        }
                    };
                    // The app's code: a panic there must not end the sends. The panic hook has reported it, and an
                    // observer that panicked is not called again.
                    if let (Some(change), Some(observer)) = (change, &on_delivery)
                        && catch_unwind(AssertUnwindSafe(|| (observer.0)(change))).is_err()
                    {
                        on_delivery = None;
                    }
                    if answers.send(Answer { id, outcome }).is_err() {
                        break;
                    }
                    if let Some(owner) = notify {
                        // A full queue already wakes serve_queue. The Feed uses its own latch.
                        drop(owner.tx.try_send(Message::Answered));
                        owner.wake();
                    }
                }
            })?;
        Ok(Self {
            requests,
            answers: received,
        })
    }
}

/// The cost of the next line, with a comma or newline and the JSON array framing.
fn batch_size(bytes: usize, count: usize, line: &str, rum: bool) -> Option<usize> {
    let next = bytes.saturating_add(line.len()).saturating_add(1);
    (count < BATCH_LOGS && next.saturating_add(usize::from(!rum)) <= BATCH_BYTES).then_some(next)
}

fn fitting_prefix(lines: &[String], bytes: &mut usize, count: usize, rum: bool) -> usize {
    let mut sent = 0usize;
    for line in lines {
        let Some(next) = batch_size(*bytes, count.saturating_add(sent), line, rum) else {
            break;
        };
        *bytes = next;
        sent = sent.saturating_add(1);
    }
    sent
}

/// Whether `line` is a window log.
pub(crate) fn is_window(line: &str) -> bool {
    serde_json::from_str::<Map<String, Value>>(line)
        .ok()
        .and_then(|log| log.get("kind").and_then(Value::as_str).map(|k| k == "window"))
        .unwrap_or(false)
}

pub(crate) struct Worker {
    config: Config,
    session: String,
    counters: Arc<Counters>,
    wakes: Arc<AtomicU64>,
    transport: Transport,
    notify: Option<Arc<crate::Running>>,
    flight: Vec<Flight>,
    /// Groups that shared a permanent refusal must be tried alone.
    isolate: std::collections::BTreeSet<String>,
    closing: bool,
    queue: std::collections::VecDeque<crate::spool::Item>,
    spool: Spool,
    /// App events since the last send.
    events: Vec<Map<String, Value>>,
    windows: Vec<Closed>,
    incidents: Option<Incidents>,
    /// Recorder incidents found and not yet admitted, with the keys they are remembered by: they take their D326
    /// turn at the next send (issue 902).
    incident_logs: Vec<(String, Map<String, Value>)>,
    /// The ledger of the session's names, from the windows admitted: what a lost group defined goes back to it.
    ledger: Option<SharedLedger>,
    /// `None` when the app gave no RUM application.
    rum: Option<Rum>,
    /// The window's record pool while its UI side draws.
    collector: Option<Collector>,
    /// A completed feed can still have input observations waiting for RUM.
    closed_names: crate::window::Names,
    /// When what waits (RUM, events) goes out, if nothing else sends first.
    deadline: Option<Instant>,
}

impl Worker {
    pub(crate) fn new(
        config: Config,
        transport: Transport,
        session: String,
        counters: Arc<Counters>,
        wakes: Arc<AtomicU64>,
        wall: Wall,
    ) -> Self {
        let mono0_epoch_ms = wall.anchor_at(0);
        let rum = config
            .rum_application
            .clone()
            .map(|application| Rum::new(application, config.app.name, config.app.version, session.clone(), wall));
        let tag = session.chars().filter(char::is_ascii_hexdigit).take(8).collect();
        let mut spool = Spool::in_folder(&config.directory, tag);
        // What an earlier run could not send on, and what a crash left half written, the next window carries.
        counters.add("spool", spool.take_stale());
        counters.add("rum", spool.take_stale_rum());
        let mut worker = Self {
            rum,
            config,
            session,
            counters,
            wakes,
            transport,
            notify: None,
            flight: Vec::new(),
            isolate: Default::default(),
            closing: false,
            queue: Default::default(),
            spool,
            events: Vec::new(),
            windows: Vec::new(),
            incidents: None,
            incident_logs: Vec::new(),
            ledger: None,
            collector: None,
            closed_names: Default::default(),
            deadline: None,
        };
        for item in worker.spool.items().into_iter().filter(crate::spool::Item::is_rum) {
            if let Some((_claim, lines)) = worker.spool.claim(&item.name)
                && !worker.accepts_rum(&lines)
            {
                worker.spool.retire(&item.name, &format!("rum {}\n", lines.len()));
            }
        }
        let mut log = base("session", "session start");
        log.insert("mono0_epoch_ms".to_owned(), mono0_epoch_ms.into());
        log.insert("os".to_owned(), std::env::consts::OS.into());
        log.insert("arch".to_owned(), std::env::consts::ARCH.into());
        log.insert(
            "cpus".to_owned(),
            std::thread::available_parallelism()
                .map_or(0, std::num::NonZero::get)
                .into(),
        );
        // The displays and their refresh are FIELD-PRESENT's to report; the investigator takes 60 Hz meanwhile.
        log.insert("displays".to_owned(), Value::Array(Vec::new()));
        log.insert("telemetry_version".to_owned(), WIRE_VERSION.into());
        log.insert(
            "gui".to_owned(),
            format!("{} {}", gui::VERSION, gui::COMMIT.unwrap_or("-")).into(),
        );
        log.insert("telemetry".to_owned(), env!("CARGO_PKG_VERSION").into());
        log.insert(
            "build".to_owned(),
            if cfg!(debug_assertions) { "debug" } else { "release" }.into(),
        );
        // Without its folder the recorder writes no report, and on a phone nobody sees the error it prints
        // (issue 1245). The kind of error only: a path can name the user.
        log.insert(
            "report_folder".to_owned(),
            std::fs::create_dir_all(&worker.config.directory)
                .map_or_else(|e| format!("{:?}", e.kind()), |()| "ok".to_owned())
                .into(),
        );
        // Spooled before anything is sent: a run that ends at once is still counted, by the next one if need be.
        worker.spool_logs(Kind::Session, vec![log]);
        worker
    }

    pub(crate) fn run(mut self, rx: &Receiver<Message>, owner: Arc<crate::Running>) {
        self.notify = Some(owner);
        // What an earlier run left, and this session's start, go out at once.
        self.send(false);
        loop {
            self.apply_ready();
            let stop = if self.collector.is_some() {
                self.serve_feed(rx)
            } else {
                self.serve_queue(rx)
            };
            if stop {
                self.finish();
                return;
            }
        }
    }

    /// One wake while a pool is open: what the UI side wrote, then every queued message. Whether to stop.
    fn serve_feed(&mut self, rx: &Receiver<Message>) -> bool {
        let Some(mut collector) = self.collector.take() else {
            return false;
        };
        // Held RUM or app events bound the wait to their deadline, as on the queue; nothing held, no timer (D313).
        collector.wait(self.deadline);
        // Every return from the feed's wait, whichever side woke it or the deadline: an app event while idle stays
        // visible.
        self.woke(Sample::now());
        let gone = collector.drain(self.rum.as_mut());
        let mut now = self.deliver(&mut collector);
        if !gone {
            self.collector = Some(collector);
        } else {
            self.closed_names = collector.take_names();
        }
        let mut stop = false;
        loop {
            match rx.try_recv() {
                Ok(Message::Stop) | Err(TryRecvError::Disconnected) => {
                    stop = true;
                    break;
                }
                Ok(message) => now |= self.take(message),
                Err(TryRecvError::Empty) => break,
            }
        }
        if stop {
            return true;
        }
        if now || self.deadline.is_some_and(|at| Instant::now() >= at) {
            self.send(false);
        }
        false
    }

    /// One wake with no pool open: a message, or the interval's end. Whether to stop.
    fn serve_queue(&mut self, rx: &Receiver<Message>) -> bool {
        let message = match self.deadline {
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(Message::Stop),
            },
            None => Some(rx.recv().unwrap_or(Message::Stop)),
        };
        self.woke(Sample::now());
        match message {
            None => self.send(false),
            Some(Message::Stop) => return true,
            Some(message) => {
                if self.take(message) {
                    self.send(false);
                }
            }
        }
        false
    }

    /// A wake: counted (D300), and the clocks sampled before anything it drains is dated (R3: a sleep moves the wall
    /// clock and not the session's).
    fn woke(&mut self, at: Sample) {
        self.wakes.fetch_add(1, Ordering::Relaxed);
        if let Some(rum) = &mut self.rum {
            rum.take_clocks(at);
        }
    }

    /// Stage closed windows and hand their long tasks to RUM. Whether to send now.
    fn deliver(&mut self, collector: &mut Collector) -> bool {
        let (ready, long_tasks) = collector.take();
        let errors = collector.take_perf();
        if let Some(rum) = &mut self.rum {
            for (head, took) in long_tasks {
                rum.long_task(head, took);
            }
            for (at, detector, context) in errors {
                rum.error(at, detector, context);
            }
            if rum.has_events() {
                self.arm();
            }
        }
        if ready.is_empty() {
            return false;
        }
        self.windows.extend(ready);
        // The recorder's incidents of the run are looked for as windows close, while frames flow.
        self.collect_incidents();
        true
    }

    /// Drain the pool and persist the closing window before waiting for the outstanding POST.
    fn finish(&mut self) {
        // Stop has just been received. Local persistence consumes the same budget
        // as the answer wait, with headroom for a late macOS scheduler wake.
        let stop = Instant::now();
        let deadline = stop.checked_add(Duration::from_millis(5)).unwrap_or(stop);
        self.finish_with(|worker| worker.finish_answers_until(deadline));
    }

    fn finish_with(&mut self, wait_for_answers: impl FnOnce(&mut Self)) {
        self.closing = true;
        if let Some(rum) = &mut self.rum {
            rum.take_clocks(Sample::now());
        }
        if let Some(mut collector) = self.collector.take() {
            collector.stop(self.rum.as_mut());
            self.deliver(&mut collector);
            self.closed_names = collector.take_names();
        }
        self.collect_incidents();
        self.send(true);
        let pending = self.closed_names.pending_count();
        self.counters.add("pending_names", pending);
        let mut carry = self.counters.carry();
        if self.spool.add_carry(&carry) {
            carry.clear();
        }
        #[cfg(test)]
        conserve::checkpoint("staged");
        wait_for_answers(self);
        #[cfg(test)]
        conserve::checkpoint("answered");
        self.apply_ready();
        for flight in &self.flight {
            if flight.claim.is_none() {
                self.spool.offered(&flight.id, flight.range.len());
            }
        }
        let mut offers = String::new();
        let mut uncertain = 0usize;
        while let Some((submitted, unsent)) = self.spool.pop_memory(&mut offers) {
            uncertain = uncertain.saturating_add(submitted);
            self.counters.lose(&unsent, Loss::Spool);
            self.reoffer(&unsent);
        }
        // A permanent refusal during the wait may have returned more counts, and definitions no window can carry.
        self.counters.add(
            "pending_names",
            self.closed_names.pending_count().saturating_sub(pending),
        );
        carry.push_str(&self.counters.carry());
        offers.push_str(&carry);
        if !self.spool.add_carry(&offers) {
            if uncertain > 0 {
                carry.push_str(&format!("uncertain {uncertain}\n"));
            }
            use std::io::Write;
            drop(write!(
                std::io::stderr().lock(),
                "telemetry could not persist exit counts\n{carry}"
            ));
        }
    }

    /// Whether to send now.
    fn take(&mut self, message: Message) -> bool {
        match message {
            Message::Directory(directory) => {
                // The folder attached again keeps the set that knows what it staged already (Codex r1 finding 5); a
                // new folder takes over once the old one's staged incidents are spooled and remembered in it.
                if self.incidents.as_ref().is_none_or(|old| old.directory() != directory) {
                    self.send_incidents(epoch_millis());
                    self.incidents = Some(Incidents::new(directory));
                }
                // What an earlier run left, the crash that ended it included, goes out now.
                self.collect_incidents();
                true
            }
            Message::Event(event) => {
                if let Some(log) = event.log() {
                    self.events.push(log);
                    self.arm();
                }
                false
            }
            Message::Input(at, profiled, seen) => {
                if let Some(rum) = &mut self.rum {
                    let names = self.collector.as_ref().map_or(&self.closed_names, Collector::names);
                    rum.input(at, profiled, seen, names);
                    self.counters.add("scroll_targets", rum.take_unknown_targets());
                    self.arm();
                }
                false
            }
            Message::Feed(feed) => {
                let decoration = encode::json_len(&self.decorate(Map::new()));
                let windows = Windows::new(Arc::clone(&self.counters), decoration);
                let trace = crate::trace::Writer::open(&self.config.directory, &self.session, self.config.app.name);
                self.collector = Some(Collector::new(feed, windows, trace));
                false
            }
            Message::Stop | Message::Answered => false,
        }
    }

    /// What waits goes out within the interval, if nothing sends first.
    fn arm(&mut self) {
        if self.deadline.is_none() {
            self.deadline = Instant::now().checked_add(self.config.interval);
        }
    }

    /// Look for the recorder's incidents: each becomes a RUM error now, and its log waits for the next send, which
    /// admits it in its D326 turn (issue 902). Every call is followed by a send.
    fn collect_incidents(&mut self) {
        let Some(incidents) = &mut self.incidents else { return };
        for (key, log) in incidents.collect() {
            if log.get("incident.kind").is_some()
                && let Some(rum) = &mut self.rum
            {
                let message = log.get("message").and_then(Value::as_str).unwrap_or("incident");
                rum.error(gui::clock::nanos(Instant::now()), message, Value::Object(log.clone()));
            }
            self.incident_logs.push((key, log));
        }
    }

    /// The incidents waiting, admitted and spooled as one group. Each is done with either way: spooled is as good
    /// as sent (the spool delivers it, this run or the next), and one past the cap is counted.
    fn send_incidents(&mut self, now: u64) {
        if self.incident_logs.is_empty() {
            return;
        }
        let (keys, logs): (Vec<_>, Vec<_>) = std::mem::take(&mut self.incident_logs).into_iter().unzip();
        let mut lines = Vec::new();
        self.admit_logs(Kind::Other, logs, now, &mut lines, &mut None);
        self.put(Kind::Other, &lines, now);
        if let Some(incidents) = &mut self.incidents {
            for key in keys {
                incidents.sent(key);
            }
            incidents.save();
        }
    }

    /// Decorate `logs`, hold each under the hard stop and the daily cap (D310: everything sent), and spool them as
    /// one group of `kind`. What cannot go is lost and counted ([`Counters::lose`]). A window's logs come window log
    /// first, then frames in order of interest, and once one of them is lost the rest of the window goes with it: what
    /// the cap keeps is the profile first, and a window's frames never arrive without their window log.
    fn spool_logs(&mut self, kind: Kind, logs: Vec<Map<String, Value>>) {
        let now = epoch_millis();
        let mut lines = Vec::new();
        self.admit_logs(kind, logs, now, &mut lines, &mut None);
        self.put(kind, &lines, now);
    }

    fn admit_logs(
        &mut self,
        kind: Kind,
        logs: impl IntoIterator<Item = Map<String, Value>>,
        now: u64,
        lines: &mut Vec<String>,
        window_lost: &mut Option<Loss>,
    ) {
        // Each log's line, serialised before the day's ledger is locked, and whether it was cut to fit or is lost.
        let mut waiting: Vec<(String, Result<bool, Loss>)> = Vec::new();
        for mut log in logs {
            if kind == Kind::Window && log.get("kind").is_some_and(|kind| kind == "window") {
                // RUM can finish actions after the collector built this window.
                for key in ["rum", "scroll_targets"] {
                    let field = format!("dropped.{key}");
                    let previous = log.get(&field).and_then(Value::as_u64).unwrap_or_default();
                    log.insert(field, previous.saturating_add(self.counters.take_count(key)).into());
                }
            }
            let mut log = self.decorate(log);
            let cut = hard_stop(&mut log);
            let Ok(line) = serde_json::to_string(&log) else {
                continue;
            };
            let frames_log = log.get("kind").and_then(Value::as_str) == Some("frames");
            waiting.push(match cut {
                Some(cut) if cut == 0 || !frames_log => (line, Ok(cut > 0)),
                // Its keys alone pass the limit; a frames log cut loses its records, so it goes whole.
                _ => (line, Err(Loss::Cut)),
            });
        }
        if waiting.is_empty() {
            return;
        }
        let window = kind == Kind::Window;
        let lost_before = *window_lost;
        let losses = self.spool.admit_day(now, kind, |charge| {
            let mut lost = lost_before;
            let mut losses = Vec::with_capacity(waiting.len());
            for (line, fate) in &waiting {
                let loss = match (lost, fate) {
                    (Some(loss), _) => Some(loss),
                    (None, Err(loss)) => Some(*loss),
                    (None, Ok(_)) => (!charge(line.len())).then_some(Loss::Volume),
                };
                if window {
                    lost = loss;
                }
                losses.push(loss);
            }
            losses
        });
        for ((line, fate), loss) in waiting.into_iter().zip(losses) {
            if let Some(loss) = loss {
                self.counters.lose(&[line], loss);
                if window {
                    *window_lost = Some(loss);
                }
            } else {
                if fate == Ok(true) {
                    self.counters.add("cut", 1);
                }
                lines.push(line);
            }
        }
    }

    fn put(&mut self, kind: Kind, lines: &[String], now: u64) -> bool {
        let flight = &self.flight;
        let put = self.spool.put_while_sending(kind, lines, now, &self.session, |name| {
            flight.iter().any(|f| f.id == name)
        });
        if !put.admitted {
            self.counters.lose(lines, Loss::Spool);
        }
        for group in put.dropped {
            self.counters.lose(&group, Loss::Spool);
            self.reoffer(&group);
        }
        for group in put.retired {
            self.reoffer_retired(&group);
        }
        put.admitted
    }

    /// `lines`, of a group admitted and then lost for good (the spool, a refusal, a cut), are counted already: what
    /// they defined is offered again (issue 901, `docs/research-2026-12-12-telemetry-data-loss.md`). A name that no
    /// ledger of this worker counted (another run's session) cannot be, and is counted in `dropped.pending_names`; a
    /// view is RUM's to snapshot again.
    fn reoffer(&mut self, lines: &[String]) {
        self.reoffer_lines(lines, false);
    }

    /// [`Self::reoffer`] for a window group the spool retired: its commit counted another session's definitions
    /// already (`Spool::retire_window`), so only this session's are taken here.
    fn reoffer_retired(&mut self, lines: &[String]) {
        self.reoffer_lines(lines, true);
    }

    fn reoffer_lines(&mut self, lines: &[String], retired: bool) {
        let mut unknown = 0u64;
        let mut views = Vec::new();
        for line in lines {
            let Ok(log) = serde_json::from_str::<Map<String, Value>>(line) else {
                continue;
            };
            if log.contains_key("application") && log.contains_key("type") {
                views.push(Value::Object(log));
                continue;
            }
            let ours = log.get("session_id").and_then(Value::as_str) == Some(self.session.as_str());
            if ours || !retired {
                unknown = unknown.saturating_add(self.lose_definitions(ours, Def::carried(&log)));
            }
        }
        self.counters.add("pending_names", unknown);
        if let Some(rum) = &mut self.rum {
            rum.lost(&views);
        }
        if self.rum.as_ref().is_some_and(Rum::has_events) {
            self.arm();
        }
    }

    /// `defs`, carried by an admitted log of this session (`ours`) or another's, lost their carrier: what this
    /// session's ledger counted goes back to it to offer again; how many cannot be (the caller counts them in
    /// `dropped.pending_names`).
    fn lose_definitions(&self, ours: bool, defs: Vec<Def>) -> u64 {
        let mut unknown = 0u64;
        for def in defs {
            let offered = ours && self.ledger.as_ref().is_some_and(|ledger| ledger.borrow_mut().lost(def));
            unknown = unknown.saturating_add(u64::from(!offered));
        }
        unknown
    }

    /// `lost`, the head of a RUM group refused or cut for good, leaves `rest` to go on (Codex r1 finding 1, D327).
    /// An action there whose view's only admitted snapshot went with `lost` goes with a fresh snapshot of its view put
    /// before it; when the view is not this run's to snapshot, or the cap has no room for it, the action is held
    /// back. No action is delivered without its view. Nothing is committed until [`Self::commit_paired`].
    fn pair_views(&mut self, lost: &[String], rest: &[String]) -> (Vec<String>, Paired) {
        let parse = |line: &String| serde_json::from_str::<Value>(line).ok();
        let view_of = |event: &Value| event.pointer("/view/id").and_then(Value::as_str).map(str::to_owned);
        let views = |lines: &[String]| -> BTreeSet<String> {
            lines
                .iter()
                .filter_map(parse)
                .filter(|event| event["type"] == "view")
                .filter_map(|event| view_of(&event))
                .collect()
        };
        let kept = views(rest);
        let orphaned: BTreeSet<String> = views(lost)
            .into_iter()
            .filter(|id| !kept.contains(id) && !self.rum.as_ref().is_some_and(|rum| rum.held_elsewhere(id)))
            .collect();
        let mut paired = Paired::default();
        if orphaned.is_empty() {
            return (rest.to_vec(), paired);
        }
        let now = epoch_millis();
        let mut snapshots: BTreeMap<String, bool> = BTreeMap::new();
        let mut out = Vec::with_capacity(rest.len().saturating_add(orphaned.len()));
        for line in rest {
            let action_of = parse(line)
                .filter(|event| event["type"] == "action")
                .and_then(|event| view_of(&event))
                .filter(|id| orphaned.contains(id));
            if let Some(id) = action_of {
                let goes = match snapshots.get(&id) {
                    Some(goes) => *goes,
                    None => {
                        let snapshot = self
                            .rum
                            .as_mut()
                            .and_then(|rum| rum.snapshot_view(&id))
                            .filter(|snapshot| self.spool.admit_day(now, Kind::Rum, |charge| charge(snapshot.len())));
                        let goes = snapshot.is_some();
                        if let Some(snapshot) = snapshot {
                            out.push(snapshot);
                            paired.views.insert(id.clone());
                        }
                        snapshots.insert(id, goes);
                        goes
                    }
                };
                if !goes {
                    paired.held_back = paired.held_back.saturating_add(1);
                    continue;
                }
            }
            out.push(line.clone());
        }
        (out, paired)
    }

    /// The group [`Self::pair_views`] rebuilt is durable: its snapshots count as admitted, its held-back actions as
    /// dropped.
    fn commit_paired(&mut self, paired: Paired) {
        self.counters.add("rum", paired.held_back);
        if let Some(rum) = &mut self.rum
            && !paired.views.is_empty()
        {
            rum.commit_paired(paired.views);
        }
    }

    fn decorate(&self, log: Map<String, Value>) -> Map<String, Value> {
        decorate(&self.config.app, &self.session, log)
    }

    /// Send what waits: the app's events (spooled first), RUM, then the spool, oldest first. What fails stays.
    fn send(&mut self, last: bool) {
        let deadline = self.deadline.take();
        let due = deadline.is_some_and(|at| Instant::now() >= at);
        if let Some(rum) = &mut self.rum {
            let names = self.collector.as_ref().map_or(&self.closed_names, Collector::names);
            rum.prepare(last, due, names);
            self.counters.add("scroll_targets", rum.take_unknown_targets());
            self.counters.add("rum", rum.take_dropped());
        }
        let now = epoch_millis();
        // Admit each tier across all ready windows. Keep the resulting lines of
        // each window in one spool group for eviction and refusal accounting.
        let mut windows: Vec<_> = std::mem::take(&mut self.windows)
            .into_iter()
            .map(|mut closed| {
                let mut logs = std::mem::take(&mut closed.logs).into_iter();
                let mut lines = Vec::new();
                let mut lost = None;
                self.admit_logs(
                    Kind::Window,
                    logs.by_ref().take(closed.profile_end),
                    now,
                    &mut lines,
                    &mut lost,
                );
                (
                    logs,
                    closed.priority_end.saturating_sub(closed.profile_end),
                    lines,
                    lost,
                    closed,
                )
            })
            .collect();
        for (logs, count, lines, lost, _) in &mut windows {
            self.admit_logs(Kind::Window, logs.by_ref().take(*count), now, lines, lost);
        }
        // Recorder incidents rank with RUM errors (D326 tier 3), as each is also sent as one: after the profiles and
        // the detector/jank frames, before views, app events and ordinary frames (issue 902).
        self.send_incidents(now);
        if let Some(rum) = &mut self.rum {
            let waiting = rum.take_lines();
            let (lines, views) = if waiting.is_empty() {
                Default::default()
            } else {
                let decision = self
                    .spool
                    .admit_day(now, Kind::Rum, |charge| rum.decide(&waiting, charge));
                rum.admit_lines(waiting, decision)
            };
            self.counters.add("rum", rum.take_dropped());
            let pending = rum.pending();
            if self.put(Kind::Rum, &lines, now)
                && let Some(rum) = &mut self.rum
            {
                rum.commit_views(views);
            }
            if !last && pending {
                self.deadline = deadline;
                self.arm();
            }
        }
        let events = std::mem::take(&mut self.events);
        let mut event_lines = Vec::new();
        self.admit_logs(Kind::Other, events, now, &mut event_lines, &mut None);
        for (logs, _, mut lines, mut lost, closed) in windows {
            self.admit_logs(Kind::Window, logs, now, &mut lines, &mut lost);
            let admitted = self.put(Kind::Window, &lines, now);
            closed.admit_definitions(if admitted {
                lines.len().min(closed.profile_end)
            } else {
                0
            });
            self.ledger = Some(std::rc::Rc::clone(closed.ledger()));
        }
        #[cfg(test)]
        if last {
            conserve::checkpoint("windows staged");
        }
        self.put(Kind::Other, &event_lines, now);
        #[cfg(test)]
        if last {
            conserve::checkpoint("events staged");
        }
        if !last {
            self.apply_ready();
            self.queue = self
                .spool
                .items()
                .into_iter()
                .filter(|item| !self.flight.iter().any(|f| f.id == item.name))
                .collect();
            self.submit();
        }
    }

    fn accepts_rum(&self, lines: &[String]) -> bool {
        let event = lines.first().and_then(|s| serde_json::from_str::<Value>(s).ok());
        self.config.rum_application.is_some()
            && event
                .as_ref()
                .and_then(|v| v.pointer("/application/id"))
                .and_then(Value::as_str)
                == self.config.rum_application.as_deref()
    }

    /// Start at most one POST, holding the file claim on the owner until acknowledgement.
    fn submit(&mut self) {
        if self.closing || !self.flight.is_empty() {
            return;
        }
        let mut count = 0usize;
        let mut bytes = 0usize;
        while let Some(item) = self.queue.pop_front() {
            let rum = item.is_rum();
            if self
                .flight
                .first()
                .is_some_and(|f| f.rum != rum || self.isolate.contains(&item.name))
            {
                self.queue.push_front(item);
                break;
            }
            let Some((claim, mut lines)) = self.spool.claim(&item.name) else {
                if count > 0 {
                    self.queue.push_front(item);
                    break;
                }
                continue;
            };
            if !rum
                && lines.iter().any(|line| line.len() >= crate::volume::HARD_STOP)
                && !self.repair_oversized(&item, &mut lines)
            {
                continue;
            }
            if lines.is_empty() {
                self.spool.remove(&item.name);
                continue;
            }
            if rum && !self.accepts_rum(&lines) {
                continue;
            }
            let sent = fitting_prefix(&lines, &mut bytes, count, rum);
            if count > 0 && sent < lines.len() {
                self.queue.push_front(item);
                break;
            }
            if sent == 0 {
                if let Some((first, rest)) = lines.split_first() {
                    let first = std::slice::from_ref(first);
                    let (rest, paired) = if rum {
                        self.pair_views(first, rest)
                    } else {
                        (rest.to_vec(), Paired::default())
                    };
                    if self.spool.rewrite(&item.name, &rest) {
                        self.counters.lose(first, Loss::Cut);
                        self.reoffer(first);
                        self.commit_paired(paired);
                        self.queue.push_front(item);
                    }
                }
                continue;
            }
            let stop = sent < lines.len() || self.isolate.contains(&item.name);
            count = count.saturating_add(sent);
            self.flight.push(Flight {
                id: item.name,
                claim,
                lines: lines.into(),
                range: 0..sent,
                rum,
            });
            if stop {
                break;
            }
        }
        self.post_claims();
    }

    fn post_claims(&mut self) {
        if let Some(first) = self.flight.first() {
            let post = Post {
                id: first.id.clone(),
                groups: self
                    .flight
                    .iter()
                    .map(|f| (Arc::clone(&f.lines), f.range.clone()))
                    .collect(),
                rum: first.rum,
                notify: self.notify.clone(),
            };
            if self.transport.requests.send(post).is_err() {
                self.flight.clear();
            }
        }
    }

    /// Cut `lines` (a spooled group, some over the hard stop) to what can go, in the spool too. What a cut took off a
    /// line that goes on is counted (`cut`), and the definitions it took are lost like a lost line's (Codex r1
    /// finding 3); a line that cannot go is lost whole. False when the disk refused the rewrite: the group stays as it
    /// was, to be tried again, and nothing is counted (a loss counts once the spool no longer holds it, Claude P2).
    fn repair_oversized(&mut self, item: &crate::spool::Item, lines: &mut Vec<String>) -> bool {
        let mut repaired = lines.clone();
        let mut lost_window = false;
        let mut lost = Vec::new();
        let mut cuts = 0u64;
        let mut stripped = Vec::new();
        let session = self.session.as_str();
        repaired.retain_mut(|line| {
            if !lost_window && line.len() < crate::volume::HARD_STOP {
                return true;
            }
            if !lost_window && let Ok(mut log) = serde_json::from_str::<Map<String, Value>>(line) {
                lost_window = log.get("kind").is_some_and(|k| k == "window");
                let carried = Def::carried(&log);
                if !log.get("kind").is_some_and(|k| k == "frames")
                    && hard_stop(&mut log).is_some()
                    && let Ok(cut) = serde_json::to_string(&log)
                {
                    let kept: std::collections::HashSet<Def> = Def::carried(&log).into_iter().collect();
                    let ours = log.get("session_id").and_then(Value::as_str) == Some(session);
                    stripped.push((ours, carried.into_iter().filter(|def| !kept.contains(def)).collect()));
                    *line = cut;
                    lost_window = false;
                    cuts = cuts.saturating_add(1);
                    return true;
                }
            }
            lost.push(std::mem::take(line));
            false
        });
        if !self.spool.rewrite(&item.name, &repaired) {
            return false;
        }
        self.counters.add("cut", cuts);
        self.counters.lose(&lost, Loss::Cut);
        self.reoffer(&lost);
        let mut unknown = 0u64;
        for (ours, defs) in stripped {
            unknown = unknown.saturating_add(self.lose_definitions(ours, defs));
        }
        self.counters.add("pending_names", unknown);
        *lines = repaired;
        true
    }

    fn apply_ready(&mut self) {
        while let Ok(answer) = self.transport.answers.try_recv() {
            self.apply(answer);
        }
    }

    fn apply(&mut self, answer: Answer) {
        let Some(first) = self.flight.first() else { return };
        if answer.id != first.id {
            return;
        }
        if answer.outcome == Outcome::Unanswered {
            for f in &self.flight {
                if f.claim.is_none() {
                    self.spool.offered(&f.id, f.range.len());
                }
            }
        }
        if matches!(answer.outcome, Outcome::Retry | Outcome::Unanswered) {
            self.queue.retain(|i| i.is_rum() != first.rum);
            self.flight.clear();
        } else if answer.outcome == Outcome::Rejected && self.flight.len() > 1 {
            for flight in self.flight.drain(..).rev() {
                self.isolate.insert(flight.id.clone());
                self.queue.push_front(crate::spool::Item {
                    name: flight.id,
                    size: 0,
                });
            }
        } else {
            for flight in std::mem::take(&mut self.flight) {
                self.apply_group(flight, answer.outcome);
            }
        }
        self.submit();
    }

    fn apply_group(&mut self, mut flight: Flight, outcome: Outcome) {
        if outcome == Outcome::Rejected || flight.range.end == flight.lines.len() {
            self.isolate.remove(&flight.id);
        }
        let lines = Arc::clone(&flight.lines);
        let pending = lines.get(flight.range.start..).unwrap_or_default();
        match outcome {
            Outcome::Rejected if flight.claim.is_some() && pending.first().is_some_and(|line| is_window(line)) => {
                if self
                    .spool
                    .retire_window(&flight.id, pending, Loss::Rejected, &self.session)
                {
                    self.reoffer_retired(pending);
                }
            }
            outcome => {
                let (sent, rest) = pending.split_at(flight.range.len());
                let rejected = outcome == Outcome::Rejected;
                let lost_window = rejected && sent.iter().any(|line| is_window(line));
                let lost = if lost_window { pending } else { sent };
                let (remaining, paired) = if lost_window {
                    (Vec::new(), Paired::default())
                } else if rejected && flight.rum {
                    self.pair_views(lost, rest)
                } else {
                    (rest.to_vec(), Paired::default())
                };
                let written = self.spool.rewrite(&flight.id, &remaining);
                if rejected {
                    // A loss counts once the spool no longer holds it (Codex r1 finding 4, Claude P2): a rewrite the
                    // disk refused leaves the original whole, which is tried again and counted then.
                    if !written {
                        return;
                    }
                    self.counters.lose(lost, Loss::Rejected);
                    self.reoffer(lost);
                    self.commit_paired(paired);
                }
                if remaining.is_empty() {
                    return;
                }
                if written {
                    self.queue.push_front(crate::spool::Item {
                        name: flight.id,
                        size: 0,
                    });
                } else if !self.closing {
                    // Only a delivered piece gets here (a refused one returned above). A split group owns this POST
                    // alone. Keep its claim and send the next piece from the snapshot. On retry or exit the original
                    // replays the delivered piece: at least once on a refused disk write only, a copy the
                    // investigator drops by its event key (tools/field_profile.py `Store.fresh`).
                    let count = fitting_prefix(&remaining, &mut 0, 0, flight.rum);
                    if count > 0 {
                        flight.range = flight.range.end..flight.range.end.saturating_add(count);
                        self.flight.push(flight);
                        self.post_claims();
                    }
                }
            }
        }
    }

    #[cfg(test)]
    fn finish_answers(&mut self, budget: Duration) {
        let now = Instant::now();
        self.finish_answers_until(now.checked_add(budget).unwrap_or(now));
    }

    fn finish_answers_until(&mut self, deadline: Instant) {
        while !self.flight.is_empty() {
            // The kill point of a worker with posts outstanding, before the clock decides whether it still waits: a
            // loaded machine that spent the stop's budget on staging never reaches a timeout.
            #[cfg(test)]
            conserve::checkpoint("waiting");
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            match self.transport.answers.recv_timeout(remaining) {
                Ok(answer) => self.apply(answer),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
    }
}

/// What the intake made of `request`, and why when it did not take it.
fn post(agent: &ureq::Agent, endpoint: &str, token: &str, request: Request) -> (Outcome, String) {
    // Logs keep their own source, which their search filters on.
    let source = if request.path == "logs" { "gui" } else { SOURCE };
    let mut builder = agent
        .post(format!("{endpoint}/{}", request.path))
        .query("dd-api-key", token)
        .query("ddsource", source)
        .header("Content-Type", request.content_type)
        .header("DD-EVP-ORIGIN", source)
        .header("DD-EVP-ORIGIN-VERSION", env!("CARGO_PKG_VERSION"))
        .header("DD-REQUEST-ID", uuid());
    if let Some(encoding) = request.encoding {
        builder = builder.header("Content-Encoding", encoding);
    }
    match builder.send(&request.body[..]) {
        // X3: only a 2xx takes a log; a 304 or any other answer leaves it for the next send.
        Ok(response) if response.status().is_success() => (Outcome::Sent, String::new()),
        Ok(response) => (Outcome::Retry, format!("http status: {}", response.status().as_u16())),
        Err(error) => {
            let outcome = match error {
                ureq::Error::StatusCode(400 | 413) => Outcome::Rejected,
                ureq::Error::StatusCode(_) => Outcome::Retry,
                _ => Outcome::Unanswered,
            };
            // An error may quote the URL, which carries the token.
            (outcome, error.to_string().replace(token, "<token>"))
        }
    }
}

#[cfg(test)]
pub(crate) mod conserve;
#[cfg(test)]
mod reoffer;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_counts_rum_for_a_replaced_or_disabled_application() {
        for application in [None, Some("new")] {
            let directory = crate::testkit::folder("old-rum");
            let mut spool = Spool::in_folder(&directory, "old".into());
            let line = serde_json::json!({"type": "action", "application": {"id": "old"}}).to_string();
            spool.put(Kind::Rum, &[line.clone(), line], 1);
            let mut config = Config::new(gui::field::App::new("rum", "1"), &directory);
            config.rum_application = application.map(str::to_owned);
            config.endpoint = "http://127.0.0.1:1".to_owned();
            let counters = Arc::new(Counters::default());
            let transport = Transport::new(&config).unwrap();
            let worker = Worker::new(
                config,
                transport,
                "new".into(),
                Arc::clone(&counters),
                Arc::default(),
                Wall::fixed(0),
            );
            assert!(!worker.spool.items().iter().any(crate::spool::Item::is_rum));
            assert_eq!(
                std::fs::read_to_string(directory.join("spool/carry")).unwrap(),
                "rum 2\n"
            );
        }
    }

    /// D304: a batch never passes 5 MB of JSON nor 1,000 logs; the first line always goes.
    #[test]
    fn a_batch_is_capped_by_bytes_and_by_logs() {
        let prefix = |lines: &[String]| {
            let mut bytes = 0;
            lines
                .iter()
                .enumerate()
                .take_while(|(count, line)| {
                    let Some(next) = batch_size(bytes, *count, line, false) else {
                        return false;
                    };
                    bytes = next;
                    true
                })
                .count()
        };
        assert_eq!(prefix(&vec!["x".repeat(1_000_000); 6]), 4);
        assert_eq!(prefix(&vec!["{}".to_owned(); BATCH_LOGS + 1]), BATCH_LOGS);
    }

    /// One send writes the day's ledger once for its RUM and once for its app events, however many there are: a write
    /// for each event held the worker long enough for the record pool to fill and drop frames. Every byte is charged.
    #[test]
    fn a_send_of_many_events_writes_the_days_ledger_once_per_group() {
        const MANY: u16 = 300;
        let dir = crate::testkit::folder("one-charge");
        let mut config = Config::new(gui::field::App::new("one-charge", "1.0.0"), &dir);
        config.rum_application = Some("local".to_owned());
        config.endpoint = "http://127.0.0.1:1".to_owned();
        let transport = Transport::new(&config).unwrap();
        let mut worker = Worker::new(
            config,
            transport,
            "one-charge".to_owned(),
            Arc::default(),
            Arc::default(),
            Wall::fixed(0),
        );
        let bytes = |worker: &Worker| -> usize {
            let items = worker.spool.items();
            let lines = items.iter().flat_map(|item| worker.spool.claim(&item.name).unwrap().1);
            lines.map(|line| line.len()).sum()
        };
        let used = |worker: &Worker| -> usize {
            let ledger = std::fs::read_to_string(worker.config.directory.join("spool/volume")).unwrap();
            ledger.trim().split_once(' ').unwrap().1.parse().unwrap()
        };
        let (writes, spooled, charged) = (worker.spool.day_writes, bytes(&worker), used(&worker));
        for visit in 0..MANY {
            let head = encode::Head {
                page: visit,
                t0_ns: u64::from(visit),
                ..Default::default()
            };
            worker.rum.as_mut().unwrap().frame(head, || format!("page {visit}"));
            worker.events.push(base("event", "many"));
        }
        worker.send(true);
        assert_eq!(worker.spool.day_writes - writes, 2);
        let logs: u64 = worker.spool.items().iter().map(crate::spool::Item::logs).sum();
        assert_eq!(
            logs,
            1 + 2 * u64::from(MANY),
            "the session's log, every view and every event"
        );
        assert_eq!(used(&worker) - charged, bytes(&worker) - spooled);
        drop(std::fs::remove_dir_all(&dir));
    }

    /// C1, C2 (r1 review): a window log the daily cap refuses gives back the drop counts it carried, so the next
    /// window carries them; its frames are counted once (its frames logs add nothing to its total).
    #[test]
    fn a_refused_window_gives_back_its_counts() {
        use crate::testkit::{self, Stub};
        use crate::window::Windows;
        use gui::profile::{NameDelta, PageLabel};

        let stub = Stub::start();
        stub.answer(&[400]);
        let dir = testkit::folder("refused-window");
        let mut config = Config::new(gui::field::App::new("c1", "1.0.0"), &dir);
        config.rum_application = None;
        config.endpoint = stub.url;
        let counters = Arc::new(Counters::default());
        let transport = Transport::new(&config).unwrap();
        let mut worker = Worker::new(
            config,
            transport,
            "c1".to_owned(),
            Arc::clone(&counters),
            Arc::default(),
            Wall::fixed(0),
        );
        // The session log is refused for good.
        worker.send(false);
        worker.finish_answers(Duration::from_secs(5));
        assert_eq!(counters.rejected.load(Ordering::Relaxed), 1);
        let used = usize::try_from(crate::volume::RECORDS_DAY_BYTES.saturating_sub(10_000)).unwrap();
        assert!(worker.spool.take_day(epoch_millis(), used));
        let mut windows = Windows::new(Arc::clone(&counters), 200);
        for id in 1..=40u16 {
            let name: &'static str = Box::leak(format!("page {id}").into_boxed_str());
            windows.name(NameDelta::Page {
                id,
                name: PageLabel::Named(name),
            });
        }
        for i in 0..41u64 {
            let page = u16::try_from(i.checked_rem(40).unwrap().saturating_add(1)).unwrap();
            windows.block(&testkit::block(i.saturating_mul(1_000_000), page, 0, 4, i), 0);
        }
        // A frame of window 1 closes window 0, which the cap refuses.
        windows.block(&testkit::block(10_500_000_000, 1, 0, 4, 99), 0);
        let (closed, _) = windows.take();
        let refused = closed[0].logs.len();
        assert!(encode::json_len(&closed[0].logs[0]) > 10_000);
        worker.spool_logs(Kind::Window, closed[0].logs.clone());
        for i in 1..3u64 {
            windows.block(&testkit::block(10_500_000_000_u64.saturating_add(i), 1, 0, 4, i), 0);
        }
        windows.close(Some(11_000_000_000), 0);
        let (closed, _) = windows.take();
        let next = &closed[0].logs[0];
        assert_eq!(next["frames"], Value::from(3u64));
        assert_eq!(
            next["dropped.rejected"],
            Value::from(1u64),
            "the refused window's count is carried on"
        );
        assert_eq!(next["dropped.volume"], Value::from(u64::try_from(refused).unwrap()));
        assert_eq!(
            next["dropped.volume_frames"],
            Value::from(41u64),
            "each frame counted once"
        );
        drop(std::fs::remove_dir_all(&dir));
    }

    /// D310: past the daily cap the window log is kept before its frames, so a window's frames never go without
    /// it: a small frames log that would still fit after its window log did not is dropped with it, both counted.
    #[test]
    fn the_daily_cap_never_keeps_frames_without_their_window() {
        let dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("gui-telemetry-unit")
            .join(format!("day-cap-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        let mut config = Config::new(gui::field::App::new("day-cap", "1.0.0"), &dir);
        config.rum_application = None;
        let counters = Arc::new(Counters::default());
        let transport = Transport::new(&config).unwrap();
        let mut worker = Worker::new(
            config,
            transport,
            "day-cap".to_owned(),
            Arc::clone(&counters),
            Arc::default(),
            Wall::fixed(0),
        );
        let before = worker.spool.items().len();
        // What is left of the day: 2,000 bytes.
        let used = usize::try_from(crate::volume::RECORDS_DAY_BYTES.saturating_sub(2_000)).unwrap();
        assert!(worker.spool.take_day(epoch_millis(), used));
        let mut window = base("window", "window profile");
        window.insert("profile".to_owned(), "p".repeat(3_000).into());
        window.insert("frames".to_owned(), 9u64.into());
        window.insert("frames_unsent".to_owned(), 2u64.into());
        let mut frames = base("frames", "frame records");
        frames.insert("frames".to_owned(), 7u64.into());
        worker.spool_logs(Kind::Window, vec![window, frames]);
        assert_eq!(worker.spool.items().len(), before, "nothing of the window is spooled");
        assert_eq!(counters.volume.load(Ordering::Relaxed), 2);
        // C2: the window's 9 frames, once: 2 unsent, 7 in its frames log.
        assert_eq!(counters.volume_frames.load(Ordering::Relaxed), 9);
        drop(std::fs::remove_dir_all(&dir));
    }
}
