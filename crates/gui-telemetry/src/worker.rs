//! The worker: the one thread that spools and sends (ADR-0051 §7).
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
/// log is gone for good (the daily cap, the spool, a refusal, the hard stop: [`Worker::lose`]), so the next window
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
}

/// The `dropped.<key>` counts, in the order a window log carries them.
const DROPPED: [&str; 10] = [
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

    /// Every count as `key count` lines, reset: what a stopping worker keeps for the next run.
    fn carry(&self) -> String {
        let mut lines = Vec::new();
        for key in DROPPED.into_iter().chain(FEED_LOSSES) {
            let n = self.counter(key).map_or(0, |c| c.swap(0, Ordering::Relaxed));
            if n > 0 {
                lines.push(format!("{key} {n}\n"));
            }
        }
        lines.concat()
    }

    /// Add what an earlier run kept ([`Self::carry`]).
    fn absorb(&self, text: &str) {
        for line in text.lines() {
            if let Some((key, n)) = line.split_once(' ')
                && let Ok(n) = n.trim().parse::<u64>()
            {
                self.add(key, n);
            }
        }
    }
}

pub(crate) enum Message {
    /// Where the field recorder writes.
    Directory(PathBuf),
    Event(Map<String, Value>),
    /// What the user did, and when.
    Input(u64, bool, gui::observe::InputSeen),
    /// The window's record pool: the worker waits on it from now on.
    Feed(gui::profile::Feed),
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

/// A logs request being built: the JSON array and which spooled groups' lines it holds.
#[derive(Default)]
struct Batch {
    body: Vec<u8>,
    logs: usize,
    parts: Vec<Part>,
    /// Completed groups awaiting acknowledgement. The group still being read has its own guard.
    claims: Vec<Claim>,
}

/// The lines of one spooled group a request holds: its lines `to` on are not in it.
#[derive(Debug, PartialEq, Eq)]
struct Part {
    group: String,
    to: usize,
    lines: Vec<String>,
}

impl Batch {
    fn fits(&self, line: &str) -> bool {
        self.logs == 0
            || (self.logs < BATCH_LOGS && self.body.len().saturating_add(line.len()).saturating_add(2) <= BATCH_BYTES)
    }

    /// Add line `at` of `group`.
    fn push(&mut self, group: &str, at: usize, line: &str) {
        self.body.push(if self.logs == 0 { b'[' } else { b',' });
        self.body.extend_from_slice(line.as_bytes());
        self.logs = self.logs.saturating_add(1);
        let to = at.saturating_add(1);
        match self.parts.last_mut() {
            Some(part) if part.group == group => {
                part.to = to;
                part.lines.push(line.to_owned());
            }
            _ => self.parts.push(Part {
                group: group.to_owned(),
                to,
                lines: vec![line.to_owned()],
            }),
        }
    }
}

/// What a request's answer leaves the spool's walk to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    /// Go on.
    Go,
    /// The group being read is gone (its window log was refused): go on with the next.
    NextGroup,
    /// The intake did not take it: stop, and try again at the next send.
    Stop,
}

/// Whether `line` is a window log.
fn is_window(line: &str) -> bool {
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
    agent: ureq::Agent,
    spool: Spool,
    /// App events since the last send.
    events: Vec<Map<String, Value>>,
    windows: Vec<Closed>,
    incidents: Option<Incidents>,
    /// `None` when the app gave no RUM application.
    rum: Option<Rum>,
    /// The window's record pool while its UI side draws.
    collector: Option<Collector>,
    /// The epoch ms at session-monotonic 0, for the windows' long tasks.
    mono0_epoch_ms: u64,
    /// When what waits (RUM, events) goes out, if nothing else sends first.
    deadline: Option<Instant>,
}

impl Worker {
    pub(crate) fn new(
        config: Config,
        session: String,
        counters: Arc<Counters>,
        wakes: Arc<AtomicU64>,
        mono0_epoch_ms: u64,
    ) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(SEND_TIMEOUT))
            .build()
            .into();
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
        counters.absorb(&spool.take_carry());
        counters.add("spool", spool.take_stale());
        let mut worker = Self {
            rum,
            config,
            session,
            counters,
            wakes,
            agent,
            spool,
            events: Vec::new(),
            windows: Vec::new(),
            incidents: None,
            collector: None,
            mono0_epoch_ms,
            deadline: None,
        };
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

    pub(crate) fn run(mut self, rx: &Receiver<Message>) {
        // What an earlier run left, and this session's start, go out at once.
        self.send(false);
        loop {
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

    /// The app dropped telemetry: the pool drained once more and its open window closed, then what is left sent.
    fn finish(&mut self) {
        if let Some(mut collector) = self.collector.take() {
            collector.stop(self.rum.as_mut());
            self.deliver(&mut collector);
        }
        self.collect_incidents();
        self.send(true);
        // Counts no window log carried out: the next run's first window carries them.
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
            Message::Event(log) => {
                self.events.push(log);
                self.arm();
                false
            }
            Message::Input(at, profiled, seen) => {
                if let Some(rum) = &mut self.rum {
                    rum.input(at, profiled, seen);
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
            Message::Stop => false,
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
    /// one group of `kind`. What cannot go is lost and counted ([`Self::lose`]). A window's logs come window log
    /// first, then frames in order of interest, and once one of them is lost the rest of the window goes with it: what
    /// the cap keeps is the profile first, and a window's frames never arrive without their window log.
    fn spool_logs(&mut self, kind: Kind, logs: Vec<Map<String, Value>>) {
        let now = epoch_millis();
        let mut lines = Vec::with_capacity(logs.len());
        let mut window_lost: Option<(Loss, Vec<String>)> = None;
        for mut log in logs {
            if kind == Kind::Window && log.get("kind").is_some_and(|kind| kind == "window") {
                let previous = log.get("dropped.rum").and_then(Value::as_u64).unwrap_or_default();
                let dropped = previous.saturating_add(self.counters.take_count("rum"));
                log.insert("dropped.rum".to_owned(), dropped.into());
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
                Some(loss) => self.lose(&[line], loss),
            }
        }
        if let Some((loss, rest)) = window_lost {
            self.lose(&rest, loss);
        }
        for group in self.spool.put(kind, &lines, now) {
            self.lose(&group, Loss::Spool);
        }
    }

    /// `lines`, logs of one group, are gone for good: count them under `loss`, give back the counts a window log
    /// among them carried, and count the frames each accounted for, once: a window log its `frames_unsent`, a frames
    /// log its records. A window's frames are its unsent ones and those of its frames logs, so a window lost whole
    /// counts its total, and one whose frames logs were lost (or arrived) apart from it counts nothing twice.
    fn lose(&self, lines: &[String], loss: Loss) {
        let (logs_key, frames_key) = match loss {
            Loss::Volume => ("volume", "volume_frames"),
            Loss::Spool => ("spool", "lost_frames"),
            Loss::Rejected => ("rejected", "lost_frames"),
            Loss::Cut => ("cut", "lost_frames"),
        };
        self.counters
            .add(logs_key, u64::try_from(lines.len()).unwrap_or(u64::MAX));
        for line in lines {
            let Ok(log) = serde_json::from_str::<Map<String, Value>>(line) else {
                continue;
            };
            let count = |key: &str| log.get(key).and_then(Value::as_u64).unwrap_or(0);
            match log.get("kind").and_then(Value::as_str) {
                Some("window") => {
                    self.counters.give_back(&log);
                    self.counters.add(frames_key, count("frames_unsent"));
                    self.counters.add("lost_presents", count("presents_unsent"));
                }
                Some("frames") => {
                    self.counters.add(frames_key, count("frames"));
                    self.counters.add("lost_presents", count("presents"));
                }
                _ => {}
            }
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
            rum.prepare(last, due);
            self.counters.add("rum", rum.take_dropped());
        }
        for closed in std::mem::take(&mut self.windows) {
            self.spool_logs(Kind::Window, closed.logs);
        }
        if !self.events.is_empty() {
            let events = std::mem::take(&mut self.events);
            self.spool_logs(Kind::Other, events);
        }
        let (agent, config) = (&self.agent, &self.config);
        if let Some(rum) = &mut self.rum {
            let token = config.rum_token.as_deref().unwrap_or(&config.token);
            let mut outcome = Outcome::Sent;
            rum.send(|request| {
                outcome = post(agent, &config.endpoint, token, request);
                outcome == Outcome::Sent
            });
            if outcome == Outcome::Rejected || last {
                rum.discard_events();
            }
            self.counters.add("rum", rum.take_dropped());
            if !last && rum.pending() {
                self.deadline = deadline;
                self.arm();
            }
        }
        self.send_spool();
    }

    /// The spool, oldest first, in requests within D304's limits; a group can span requests.
    fn send_spool(&mut self) {
        let mut batch = Batch::default();
        for item in self.spool.items() {
            let Some((claim, lines)) = self.spool.claim(&item.name) else {
                continue;
            };
            if lines.is_empty() {
                self.spool.remove(&item.name);
                continue;
            }
            for (at, line) in lines.iter().enumerate() {
                if !batch.fits(line) {
                    match self.flush(&mut batch, Some((&item.name, &lines))) {
                        Flow::Go => {}
                        Flow::NextGroup => break,
                        Flow::Stop => return,
                    }
                }
                batch.push(&item.name, at, line);
            }
            batch.claims.extend(claim);
        }
        if batch.logs > 0 {
            self.flush(&mut batch, None);
        }
    }

    /// Post `batch`. Once the intake took it, or refused it for good, every group in it keeps only what is not in it
    /// (X2: a group partly sent is rewritten with the rest, so nothing taken is sent again); a refusal loses the logs
    /// and, when a window log is among them, the rest of its window too. `reading` is the group being read and its
    /// lines: the only one a request can hold part of.
    fn flush(&mut self, batch: &mut Batch, reading: Option<(&str, &[String])>) -> Flow {
        let mut body = std::mem::take(&mut batch.body);
        body.push(b']');
        let request = Request {
            path: "logs",
            content_type: "application/json",
            encoding: Some("deflate"),
            body: encode::zlib(&body),
        };
        let outcome = post(&self.agent, &self.config.endpoint, &self.config.token, request);
        let _claims = std::mem::take(&mut batch.claims);
        batch.logs = 0;
        let parts = std::mem::take(&mut batch.parts);
        if outcome == Outcome::Retry {
            return Flow::Stop;
        }
        let mut flow = Flow::Go;
        for part in parts {
            let rest = match reading {
                Some((group, lines)) if group == part.group => lines.get(part.to..).unwrap_or(&[]),
                _ => &[],
            };
            if outcome == Outcome::Rejected {
                if !rest.is_empty() && part.lines.iter().any(|l| is_window(l)) {
                    // The window log refused: its frames go with it, counted once with it.
                    let mut gone = part.lines;
                    gone.extend_from_slice(rest);
                    self.lose(&gone, Loss::Rejected);
                    self.spool.remove(&part.group);
                    flow = Flow::NextGroup;
                    continue;
                }
                self.lose(&part.lines, Loss::Rejected);
            }
            self.spool.rewrite(&part.group, rest);
        }
        flow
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
mod conserve;

#[cfg(test)]
mod tests {
    use super::*;

    /// D304: a batch never passes 5 MB of JSON nor 1,000 logs; the first line always goes.
    #[test]
    fn a_batch_is_capped_by_bytes_and_by_logs() {
        let mut batch = Batch::default();
        let big = "x".repeat(1_000_000);
        assert!(batch.fits(&big));
        for at in 0..4 {
            batch.push("a", at, &big);
        }
        assert!(!batch.fits(&big), "a fifth 1 MB log would pass 5 MB");
        assert!(batch.fits("{}"));
        let mut many = Batch::default();
        for at in 0..BATCH_LOGS {
            assert!(many.fits("{}"));
            many.push("b", at, "{}");
        }
        assert!(!many.fits("{}"));
        assert_eq!(many.parts.len(), 1);
        assert_eq!(many.parts[0].to, BATCH_LOGS);
        assert_eq!(many.parts[0].lines.len(), BATCH_LOGS);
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
        let mut worker = Worker::new(config, "c1".to_owned(), Arc::clone(&counters), Arc::default(), 0);
        // The session log is refused for good.
        worker.send(false);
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
        let mut worker = Worker::new(config, "day-cap".to_owned(), Arc::clone(&counters), Arc::default(), 0);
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
