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

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::encode::{self, hard_stop};
use crate::incidents::Incidents;
use crate::rum::{Request, Rum, SOURCE, uuid};
use crate::spool::{Claim, Kind, Spool};
use crate::volume::{BATCH_BYTES, BATCH_LOGS};
use crate::window::{Closed, Collector, Windows};
use crate::{Config, epoch_millis};

const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// The wire version the session log names (ADR-0051's shapes; 1 was the summed `frames` log).
const WIRE_VERSION: u64 = 2;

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
}

/// The `dropped.<key>` counts, in the order a window log carries them.
const DROPPED: [&str; 11] = [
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
            _ => return None,
        })
    }

    fn add(&self, key: &str, n: u64) {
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

/// Copy borrowed attributes into one allocation on the calling thread. The
/// worker builds the JSON map, preserving event time across queue delays.
pub(crate) struct AppEvent {
    name: &'static str,
    date: u64,
    attributes: Vec<u8>,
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
            name,
            date: epoch_millis(),
            attributes: bytes,
            pending: Some(Arc::clone(counters)),
        }
    }

    fn log(mut self) -> Option<Map<String, Value>> {
        let mut log = base("event", self.name);
        log.insert("date".to_owned(), self.date.into());
        let mut at = 0usize;
        while at < self.attributes.len() {
            let mut field = || {
                let len = usize::try_from(encode::get_varint(&self.attributes, &mut at)?).ok()?;
                let end = at.checked_add(len)?;
                let text = std::str::from_utf8(self.attributes.get(at..end)?).ok()?;
                at = end;
                Some(text)
            };
            log.insert(format!("app.{}", field()?), field()?.into());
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
    log.insert(
        "ddtags".to_owned(),
        format!(
            "env:field,version:{},os:{},arch:{}",
            app.version,
            std::env::consts::OS,
            std::env::consts::ARCH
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
    /// No answer, or one worth another try (5xx, 403, 408, 429).
    Retry,
}

/// A single spooled group, claimed until its answer is applied or the owner exits.
struct Flight {
    id: String,
    claim: Option<Claim>,
    lines: Vec<String>,
    sent: usize,
    rum: bool,
}

struct Post {
    id: String,
    request: Request,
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
        let logs_token = config.token.clone();
        let rum_token = config.rum_token.clone().unwrap_or_else(|| logs_token.clone());
        // Dropping the owner disconnects both channels. A POST still underway can finish
        // on its own, without retaining a spool claim or mutating any install state.
        std::thread::Builder::new()
            .name("telemetry POST".into())
            .spawn(move || {
                let agent = ureq::Agent::config_builder()
                    .timeout_global(Some(SEND_TIMEOUT))
                    .build()
                    .into();
                for Post { id, request, notify } in posts {
                    let token = if request.path == "rum" { &rum_token } else { &logs_token };
                    let outcome = post(&agent, &endpoint, token, request);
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

/// The largest prefix that fits a logs request, including brackets and separators.
fn prefix(lines: &[String]) -> usize {
    let mut bytes = 2usize;
    let mut count = 0usize;
    for line in lines.iter().take(BATCH_LOGS) {
        bytes = bytes.saturating_add(line.len()).saturating_add(usize::from(count > 0));
        if count > 0 && bytes > BATCH_BYTES {
            break;
        }
        count = count.saturating_add(1);
    }
    count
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
    flight: Option<Flight>,
    closing: bool,
    queue: std::collections::VecDeque<crate::spool::Item>,
    spool: Spool,
    /// App events since the last send.
    events: Vec<Map<String, Value>>,
    windows: Vec<Closed>,
    incidents: Option<Incidents>,
    /// `None` when the app gave no RUM application.
    rum: Option<Rum>,
    /// The window's record pool while its UI side draws.
    collector: Option<Collector>,
    /// A completed feed can still have input observations waiting for RUM.
    closed_names: crate::window::Names,
    /// The epoch ms at session-monotonic 0, for the windows' long tasks.
    mono0_epoch_ms: u64,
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
        mono0_epoch_ms: u64,
    ) -> Self {
        let rum = config.rum_application.clone().map(|application| {
            Rum::new(
                application,
                config.app.name,
                config.app.version,
                session.clone(),
                mono0_epoch_ms,
            )
        });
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
            flight: None,
            closing: false,
            queue: Default::default(),
            spool,
            events: Vec::new(),
            windows: Vec::new(),
            incidents: None,
            collector: None,
            closed_names: Default::default(),
            mono0_epoch_ms,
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
            format!("{} {}", gui::VERSION, option_env!("GUI_COMMIT").unwrap_or("-")).into(),
        );
        log.insert("telemetry".to_owned(), env!("CARGO_PKG_VERSION").into());
        log.insert(
            "build".to_owned(),
            if cfg!(debug_assertions) { "debug" } else { "release" }.into(),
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
        self.wakes.fetch_add(1, Ordering::Relaxed);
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
        self.wakes.fetch_add(1, Ordering::Relaxed);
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

    /// Stage closed windows and hand their long tasks to RUM. Whether to send now.
    fn deliver(&mut self, collector: &mut Collector) -> bool {
        let (ready, long_tasks) = collector.take();
        let errors = collector.take_perf();
        if let Some(rum) = &mut self.rum {
            for (head, at, took) in long_tasks {
                rum.long_task(head, at, took);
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
        self.closing = true;
        if let Some(mut collector) = self.collector.take() {
            collector.stop(self.rum.as_mut());
            self.deliver(&mut collector);
            self.closed_names = collector.take_names();
        }
        self.collect_incidents();
        self.send(true);
        self.spool.add_carry(&self.counters.carry());
        #[cfg(test)]
        conserve::checkpoint("staged");
        self.finish_answers(Duration::from_millis(100));
        #[cfg(test)]
        conserve::checkpoint("answered");
        // A permanent refusal during the wait may have returned more counts.
        let carry = self.counters.carry();
        self.spool.add_carry(&carry);
    }

    /// Whether to send now.
    fn take(&mut self, message: Message) -> bool {
        match message {
            Message::Directory(directory) => {
                self.incidents = Some(Incidents::new(directory));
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
                let windows = Windows::new(self.mono0_epoch_ms, Arc::clone(&self.counters), decoration);
                self.collector = Some(Collector::new(feed, windows));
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

    fn collect_incidents(&mut self) {
        let Some(incidents) = &mut self.incidents else { return };
        let found = incidents.collect();
        if found.is_empty() {
            return;
        }
        let mut logs = Vec::with_capacity(found.len());
        let mut keys = Vec::with_capacity(found.len());
        for (key, log) in found {
            if log.get("incident.kind").is_some()
                && let Some(rum) = &mut self.rum
            {
                let message = log.get("message").and_then(Value::as_str).unwrap_or("incident");
                rum.error(gui::clock::nanos(Instant::now()), message, Value::Object(log.clone()));
            }
            keys.push(key);
            logs.push(log);
        }
        self.spool_logs(Kind::Other, logs);
        // Spooled is as good as sent: the spool delivers it, this run or the next.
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
        let mut lines = Vec::with_capacity(logs.len());
        let mut window_lost: Option<(Loss, Vec<String>)> = None;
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
            if let Some((_, rest)) = &mut window_lost {
                rest.push(line);
                continue;
            }
            let frames_log = log.get("kind").and_then(Value::as_str) == Some("frames");
            let loss = match cut {
                // Its keys alone pass the limit; a frames log cut loses its records, so it goes whole.
                None => Some(Loss::Cut),
                Some(n) if n > 0 && frames_log => Some(Loss::Cut),
                Some(_) if !self.spool.take_day(now, line.len()) => Some(Loss::Volume),
                Some(n) => {
                    if n > 0 {
                        self.counters.add("cut", 1);
                    }
                    None
                }
            };
            match loss {
                None => lines.push(line),
                Some(loss) if kind == Kind::Window => window_lost = Some((loss, vec![line])),
                Some(loss) => self.counters.lose(&[line], loss),
            }
        }
        if let Some((loss, rest)) = window_lost {
            self.counters.lose(&rest, loss);
        }
        self.put(kind, &lines, now);
    }

    fn put(&mut self, kind: Kind, lines: &[String], now: u64) {
        let sending = self.flight.as_ref().map(|f| f.id.as_str());
        for group in self.spool.put_while_sending(kind, lines, now, sending) {
            self.counters.lose(&group, Loss::Spool);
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
        for closed in std::mem::take(&mut self.windows) {
            self.spool_logs(Kind::Window, closed.logs);
        }
        #[cfg(test)]
        if last {
            conserve::checkpoint("windows staged");
        }
        if !self.events.is_empty() {
            let events = std::mem::take(&mut self.events);
            self.spool_logs(Kind::Other, events);
        }
        #[cfg(test)]
        if last {
            conserve::checkpoint("events staged");
        }
        if let Some(rum) = &mut self.rum {
            let lines = rum.take_lines();
            let pending = rum.pending();
            self.put(Kind::Rum, &lines, epoch_millis());
            if !last && pending {
                self.deadline = deadline;
                self.arm();
            }
        }
        if !last {
            self.apply_ready();
            self.queue = self.spool.items().into();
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
        if self.closing || self.flight.is_some() {
            return;
        }
        while let Some(item) = self.queue.pop_front() {
            let Some((claim, lines)) = self.spool.claim(&item.name) else {
                continue;
            };
            if lines.is_empty() {
                self.spool.remove(&item.name);
                continue;
            }
            let rum = item.is_rum();
            let sent = if rum { lines.len() } else { prefix(&lines) };
            let request = if rum {
                if !self.accepts_rum(&lines) {
                    continue;
                }
                Request {
                    path: "rum",
                    content_type: "text/plain;charset=UTF-8",
                    encoding: None,
                    body: format!("{}\n", lines.join("\n")).into_bytes(),
                }
            } else {
                let data = lines.get(..sent).unwrap_or_default().join(",");
                Request {
                    path: "logs",
                    content_type: "application/json",
                    encoding: Some("deflate"),
                    body: encode::zlib(format!("[{data}]").as_bytes()),
                }
            };
            let post = Post {
                id: item.name.clone(),
                request,
                notify: self.notify.clone(),
            };
            if self.transport.requests.send(post).is_err() {
                return;
            }
            self.flight = Some(Flight {
                id: item.name,
                claim,
                lines,
                sent,
                rum,
            });
            return;
        }
    }

    fn apply_ready(&mut self) {
        while let Ok(answer) = self.transport.answers.try_recv() {
            self.apply(answer);
        }
    }

    fn apply(&mut self, answer: Answer) {
        let Some(flight) = self.flight.take() else { return };
        if answer.id != flight.id {
            self.flight = Some(flight);
            return;
        }
        match answer.outcome {
            Outcome::Retry => self.queue.retain(|i| i.is_rum() != flight.rum),
            Outcome::Rejected if flight.claim.is_some() && flight.lines.first().is_some_and(|line| is_window(line)) => {
                self.spool.retire_window(&flight.id, &flight.lines, Loss::Rejected);
            }
            outcome => {
                let (sent, rest) = flight.lines.split_at(flight.sent);
                let lost_window = outcome == Outcome::Rejected && sent.iter().any(|line| is_window(line));
                if outcome == Outcome::Rejected {
                    self.counters
                        .lose(if lost_window { &flight.lines } else { sent }, Loss::Rejected);
                }
                let remaining = if lost_window { &[] } else { rest };
                self.spool.rewrite(&flight.id, remaining);
                if !remaining.is_empty() {
                    self.queue.push_front(crate::spool::Item {
                        name: flight.id.clone(),
                        size: 0,
                    });
                }
            }
        }
        drop(flight);
        self.submit();
    }

    fn finish_answers(&mut self, budget: Duration) {
        let start = Instant::now();
        while self.flight.is_some() {
            let remaining = budget.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                break;
            }
            // macOS can coalesce a single 100 ms park to 250 ms. Check the
            // absolute budget between short parks, only while closing.
            match self
                .transport
                .answers
                .recv_timeout(remaining.min(Duration::from_millis(5)))
            {
                Ok(answer) => self.apply(answer),
                Err(RecvTimeoutError::Timeout) => {
                    #[cfg(test)]
                    conserve::checkpoint("waiting");
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }
}

/// What the intake made of `request`.
fn post(agent: &ureq::Agent, endpoint: &str, token: &str, request: Request) -> Outcome {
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
        Ok(response) if response.status().is_success() => Outcome::Sent,
        Ok(_) => Outcome::Retry,
        Err(ureq::Error::StatusCode(400 | 413)) => Outcome::Rejected,
        Err(_) => Outcome::Retry,
    }
}

#[cfg(test)]
pub(crate) mod conserve;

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
                0,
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
        assert_eq!(prefix(&vec!["x".repeat(1_000_000); 6]), 4);
        assert_eq!(prefix(&vec!["{}".to_owned(); BATCH_LOGS + 1]), BATCH_LOGS);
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
            0,
        );
        // The session log is refused for good.
        worker.send(false);
        worker.finish_answers(Duration::from_secs(5));
        assert_eq!(counters.rejected.load(Ordering::Relaxed), 1);
        let used = usize::try_from(crate::volume::DAY_BYTES.saturating_sub(10_000)).unwrap();
        assert!(worker.spool.take_day(epoch_millis(), used));
        let mut windows = Windows::new(0, Arc::clone(&counters), 200);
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
            0,
        );
        let before = worker.spool.items().len();
        // What is left of the day: 2,000 bytes.
        let used = usize::try_from(crate::volume::DAY_BYTES.saturating_sub(2_000)).unwrap();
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
