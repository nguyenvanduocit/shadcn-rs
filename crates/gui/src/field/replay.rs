//! Playback of the inputs to the live UI, with a fresh engine per run.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};
use web_time::{Duration, Instant};

use crate::app::{RunOptions, Scenario};
use crate::compositor::input_log::{Event, FIELD_MAGIC, InputLog, Observation, Told, V3_MAGIC};

/// The first incident reproduced or the first observation that differed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replayed {
    /// The replay encountered the recorded incident.
    Reproduced {
        /// Identifier of the incident reproduced.
        signature: u64,
        /// Log line at which the incident was reproduced.
        line: usize,
    },
    /// A replayed observation differed from the record.
    Diverged {
        /// Frame at the first differing observation.
        frame: u64,
        /// Log line being checked.
        line: usize,
        /// Description of the difference.
        why: String,
    },
    /// Replay stopped making progress inside an execution boundary.
    Hung {
        /// Frame in which progress stopped.
        frame: u64,
        /// Last log line reached.
        line: usize,
        /// Execution boundary that failed to finish.
        at: Stuck,
    },
    /// The replay failed to service scheduled work in time.
    Starved {
        /// Frame waiting for work to run.
        frame: u64,
        /// Log line at which starvation was detected.
        line: usize,
        /// Elapsed time without service.
        waited: Duration,
    },
    /// Replay reached the end of the recording without reproducing an incident or diverging.
    Clean,
}

/// Last execution boundary reached before the replay stopped responding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuck {
    /// The application's setup failed to finish.
    Setup,
    /// An engine turn failed to finish.
    Turn,
    /// Delivery of a recorded message did not finish.
    Mail {
        /// Identity of the message delivery site.
        site: u64,
        /// Occurrence of that site in the recording.
        nth: u64,
    },
}

impl std::fmt::Display for Stuck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Setup => f.write_str("setup"),
            Self::Turn => f.write_str("turn"),
            Self::Mail { site, nth } => write!(f, "mail {site:x} {nth}"),
        }
    }
}

pub(crate) const POLL: Duration = Duration::from_millis(100);
const BACKSTOP: Duration = Duration::from_secs(120);

#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Watch {
    pub window: Duration,
    pub backstop: Duration,
}

impl Watch {
    fn for_log(log: &InputLog) -> Self {
        let longest = log
            .field
            .iter()
            .flat_map(|facts| &facts.diagnostics)
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                words.next()?;
                if words.next()? != "incident" || !timing_incident(words.next()?) {
                    return None;
                }
                let duration = words.skip_while(|word| *word != "duration-ns").nth(1)?;
                // The recorder writes durations as nanoseconds, independently
                // of their position on the display clock.
                let ns = duration.parse::<u128>().ok()?;
                let secs = u64::try_from(ns / 1_000_000_000).ok()?;
                let fraction = u32::try_from(ns % 1_000_000_000).ok()?;
                Some(Duration::new(secs, fraction))
            })
            .max()
            .unwrap_or_default();
        Self {
            window: Duration::from_secs(10).saturating_add(longest.saturating_mul(4)),
            backstop: BACKSTOP,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WatchPhase {
    #[default]
    Engine,
    Setup,
    Line,
    Mail {
        site: u64,
        nth: u64,
    },
}

impl WatchPhase {
    fn slot(self) -> usize {
        match self {
            Self::Engine => 0,
            Self::Setup => 1,
            Self::Line => 2,
            Self::Mail { .. } => 3,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Progress {
    steps: u64,
    frame: u64,
    line: usize,
    phase: WatchPhase,
}
static SERIAL: Mutex<()> = Mutex::new(());
static SESSION: AtomicU64 = AtomicU64::new(1);

pub(crate) struct Origins {
    pub(crate) id: u64,
    pub(crate) seed: u64,
    pub(crate) epoch: SystemTime,
    now: AtomicU64,
    progress: Mutex<Progress>,
    cancelled: AtomicBool,
    /// The replay returned ([`Ended`]): its threads that outlive it read the
    /// process's clock and seed again.
    ended: AtomicBool,
}

/// The replay this thread belongs to while it runs: its UI thread, or a
/// thread of it that runs app code ([`Member`]). Any other thread of the
/// process, a test running beside a replay among them, reads its own clock
/// and seed (issue 979), and so does a member once its replay has returned
/// (a job that outlives it, issue 990).
pub(crate) fn origins() -> Option<Arc<Origins>> {
    MEMBER
        .try_initialized(|slot| slot.borrow().clone())
        .flatten()
        .filter(|origin| !origin.ended.load(Ordering::Acquire))
}

/// Ends a replay's membership as [`execute`] leaves, whichever way: a
/// return, a watchdog verdict while its thread still runs, or an unwind.
struct Ended(Arc<Origins>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.ended.store(true, Ordering::Release);
    }
}

/// The replay a thread being started belongs to, carried from the thread
/// that starts it by [`crate::port::app_thread`], which starts every engine
/// thread that runs app code (class 23: a `gui::spawn` job or a list's view
/// worker of a replay draws the replay's seed and reads its clock, as the
/// live one read the live ones).
pub(crate) struct Member(Option<Arc<Origins>>);

impl Member {
    /// The replay of the calling thread, if any.
    pub(crate) fn here() -> Self {
        Self(origins())
    }

    /// Join the new thread, the caller, to that replay.
    pub(crate) fn enter(self) {
        if let Some(origin) = self.0 {
            MEMBER.with_borrow_mut(|slot| *slot = Some(origin));
        }
    }
}

impl Origins {
    pub(crate) fn is_ui(&self) -> bool {
        PUBLISHER
            .try_initialized(|slot| slot.borrow().as_ref().is_some_and(|owner| owner.id == self.id))
            .unwrap_or(false)
    }

    pub(crate) fn time(&self) -> Duration {
        Duration::from_nanos(self.now.load(Ordering::Acquire))
    }
}

crate::engine::engine_local! {
    [Shared("only the replay UI publishes its scripted input clock")]
    static PUBLISHER: RefCell<Option<Arc<Origins>>> = RefCell::new(None);
    [Shared("a replay's clock and seed reach only the threads of that replay")]
    static MEMBER: RefCell<Option<Arc<Origins>>> = RefCell::new(None);
}

pub(crate) fn publish_time(time: Duration) {
    if crate::engine::field_world_is_live() {
        PUBLISHER.try_initialized(|slot| {
            if let Some(origin) = slot.borrow().as_ref() {
                origin.now.store(crate::clock::Moment::nanos(time), Ordering::Release);
            }
        });
    }
}

fn published<R>(read: impl FnOnce(&Origins) -> R) -> Option<R> {
    if !crate::engine::field_world_is_live() {
        return None;
    }
    PUBLISHER
        .try_initialized(|slot| slot.borrow().as_deref().map(read))
        .flatten()
}

pub(crate) fn cancelled() -> bool {
    published(|origin| origin.cancelled.load(Ordering::Acquire)).unwrap_or(false)
}

/// Phase changes apply only to a replay UI that has a publisher.
pub(crate) fn phase(next: WatchPhase) -> WatchPhase {
    published(|origin| {
        let mut progress = origin.progress.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut progress.phase, next)
    })
    .unwrap_or_default()
}

fn begin_line(line: usize, phase: WatchPhase) {
    published(|origin| {
        let mut progress = origin.progress.lock().unwrap_or_else(PoisonError::into_inner);
        progress.line = line;
        progress.phase = phase;
        progress.steps = progress.steps.saturating_add(1);
    });
}

#[derive(Default)]
struct Trace {
    frame: u64,
    digest: Option<(u64, u64)>,
    incidents: VecDeque<(u64, u64, usize)>,
    action: usize,
    /// Clipboard reads, text and image in one order, as recorded.
    clipboard: VecDeque<Clip>,
    reads: usize,
    /// A read asked for the other kind than the recording's read at its
    /// place: which, as said.
    misread: Option<String>,
    timings: Vec<Duration>,
    #[cfg(test)]
    digests: Vec<(u64, u64)>,
    work: Work,
}

/// One recorded clipboard read: what it gave, `None` when the clipboard held
/// none of its kind or the log kept only the length.
enum Clip {
    Text(Option<String>),
    Image(Option<crate::clipboard::Image>),
    Files(Option<Vec<std::path::PathBuf>>),
}

impl Clip {
    fn kind(&self) -> &'static str {
        match self {
            Clip::Text(_) => "text",
            Clip::Image(_) => "image",
            Clip::Files(_) => "files",
        }
    }
}

crate::engine::engine_local! {
    [Shared("replay trace belongs to its live UI thread; cold work cannot consume input")]
    static TRACE: RefCell<Option<Trace>> = RefCell::new(None);
}

#[derive(Default)]
struct Work {
    events: u64,
    allocations: Option<u64>,
}

pub(super) fn frame(number: u64, digest: u64, took: Duration) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(trace) = trace {
            trace.digest = Some((number, digest));
            #[cfg(test)]
            trace.digests.push((number, digest));
            trace.timings.push(took);
        }
    });
}

pub(super) fn incident(incident: &super::Incident) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(trace) = trace
            && !timing_incident(incident.kind)
        {
            trace
                .incidents
                .push_back((incident.frame, incident.signature(), trace.action));
        }
    });
}

pub(crate) fn active() -> bool {
    TRACE.try_initialized(|trace| trace.borrow().is_some()).unwrap_or(false)
}

/// The next recorded clipboard text read, while a replay runs: `Some` of
/// what the recording read (`None` within when it read none).
pub(crate) fn read_paste() -> Option<Option<String>> {
    read_clipboard("text", |clip| match clip {
        Clip::Text(text) => Ok(text),
        other => Err(other),
    })
}

/// The next recorded clipboard image read, as [`read_paste`].
pub(crate) fn read_paste_image() -> Option<Option<crate::clipboard::Image>> {
    read_clipboard("image", |clip| match clip {
        Clip::Image(image) => Ok(image),
        other => Err(other),
    })
}

/// The next recorded clipboard files read, as [`read_paste`].
pub(crate) fn read_paste_files() -> Option<Option<Vec<std::path::PathBuf>>> {
    read_clipboard("files", |clip| match clip {
        Clip::Files(files) => Ok(files),
        other => Err(other),
    })
}

/// The next recorded clipboard read, of `kind`, while a replay runs. A
/// read of the other kind than the recording's at its place takes that
/// place and gives nothing, and the replay diverges.
fn read_clipboard<T>(kind: &'static str, take: impl FnOnce(Clip) -> Result<Option<T>, Clip>) -> Option<Option<T>> {
    TRACE
        .try_initialized(|slot| {
            let mut trace = slot.try_borrow_mut().ok()?;
            let trace = trace.as_mut()?;
            if !crate::engine::field_world_is_live() {
                return Some(None);
            }
            trace.reads = trace.reads.saturating_add(1);
            let Some(clip) = trace.clipboard.pop_front() else {
                return Some(None);
            };
            match take(clip) {
                Ok(value) => Some(value),
                Err(recorded) => {
                    let read = trace.reads;
                    trace.misread.get_or_insert_with(|| {
                        format!(
                            "clipboard read {read} asked for {kind}, the recording read {}",
                            recorded.kind()
                        )
                    });
                    Some(None)
                }
            }
        })
        .flatten()
}

fn timing_incident(kind: &str) -> bool {
    matches!(kind, "hang" | "slow-input" | "frame-budget")
}

#[derive(Clone, Copy)]
struct Expected {
    at: f64,
    line: usize,
    frame: u64,
    signature: u64,
    external: Option<&'static str>,
    position: usize,
    last_action: usize,
}

/// Diagnostic lines are separate from the router's input stream. Index
/// both into the original text so a mismatch points at the source line.
pub(crate) struct Driver {
    records: Vec<usize>,
    expected: Option<Expected>,
    line: usize,
    digest_frame: Option<u64>,
    paste: usize,
    timed: bool,
    result: Option<Replayed>,
    redacted: bool,
}

impl Driver {
    fn new(text: &str, log: &InputLog) -> Self {
        let mut records = Vec::new();
        let mut expected = None;
        let mut last_action = 0;
        for (index, line) in text.lines().enumerate() {
            let number = index.saturating_add(1);
            let Some((stamp, rest)) = line.trim().split_once(' ') else {
                continue;
            };
            let Ok(at) = stamp.parse::<f64>() else { continue };
            if let Some(incident) = rest.strip_prefix("incident ") {
                if let Ok((kind, signature, frame)) = crate::compositor::input_log::incident_fields(incident)
                    && !timing_incident(kind)
                {
                    let external = match kind {
                        "abort" => Some("process termination"),
                        "render-failed" => Some("renderer failure"),
                        _ => None,
                    };
                    expected.get_or_insert(Expected {
                        at: at / 1000.0,
                        line: number,
                        frame,
                        signature,
                        external,
                        position: records.len(),
                        last_action,
                    });
                }
            } else if !rest.starts_with("incident-count ") && !rest.starts_with("report ") {
                let mut words = rest.split_whitespace();
                match words.next() {
                    Some("obs")
                        if !matches!(
                            words.next(),
                            Some("turn" | "grant" | "mail" | "mail-ended" | "hover" | "diverted" | "restored")
                        ) => {}
                    Some("paste" | "paste-image") => {}
                    _ => last_action = number,
                }
                records.push(number);
            }
        }
        Self {
            records,
            expected,
            line: 0,
            digest_frame: None,
            paste: 0,
            timed: !log.observed.is_empty(),
            result: None,
            redacted: log
                .field
                .as_ref()
                .is_some_and(|f| f.header.iter().any(|h| h == "content redacted")),
        }
    }

    /// Test a timed incident at its own cut, before dispatching more input.
    pub(crate) fn before(&mut self, index: usize, advance: impl FnOnce(f64)) -> bool {
        if cancelled() {
            return true;
        }
        if self.timed
            && let Some(expected) = self.expected
            && expected.position == index
        {
            self.line = expected.line;
            begin_line(self.line, WatchPhase::Line);
            advance(expected.at);
            phase(WatchPhase::Engine);
            self.result = Some(TRACE.with(|slot| {
                let trace = slot.borrow();
                self.incident_result(trace.as_ref().and_then(|t| t.incidents.front().copied()), expected)
            }));
            return true;
        }
        let next = self.records.get(index).copied();
        self.line = next.unwrap_or(self.line);
        begin_line(
            self.line,
            if next.is_some() {
                WatchPhase::Line
            } else {
                WatchPhase::Engine
            },
        );
        false
    }

    pub(crate) fn eof(&self) -> usize {
        self.records.len()
    }

    pub(crate) fn incident_time(&self) -> Option<f64> {
        self.expected.map(|event| event.at).filter(|at| at.is_finite())
    }

    pub(crate) fn action(&self) {
        TRACE.with_borrow_mut(|trace| {
            if let Some(trace) = trace {
                trace.action = self.line;
            }
        });
    }

    pub(crate) fn input(&self) {
        TRACE.with_borrow_mut(|trace| {
            if let Some(trace) = trace {
                trace.work.events = trace.work.events.saturating_add(1);
            }
        });
    }

    pub(crate) fn paste(&mut self) -> Result<(), String> {
        self.paste = self.paste.saturating_add(1);
        if TRACE.with(|t| t.borrow().as_ref().is_some_and(|t| t.reads >= self.paste)) {
            Ok(())
        } else {
            Err("recorded clipboard read did not occur".to_owned())
        }
    }

    pub(crate) fn digest(&mut self, number: u64, expected: u64) -> Result<(), String> {
        let actual = TRACE.with_borrow_mut(|trace| trace.as_mut().and_then(|t| t.digest.take()));
        self.compare_digest(number, expected, actual)
    }

    fn compare_digest(&mut self, number: u64, expected: u64, actual: Option<(u64, u64)>) -> Result<(), String> {
        self.digest_frame = Some(number);
        let comparison = match actual {
            Some((frame, digest)) if frame == number && digest == expected => Ok(()),
            Some((frame, digest)) => {
                let content = if self.redacted { " (content redacted)" } else { "" };
                Err(format!(
                    "expected frame {number} digest {expected:016x}, got frame {frame} digest {digest:016x}{content}"
                ))
            }
            None => Err(format!("frame {number} has no replay digest")),
        };
        if comparison.is_ok() {
            self.digest_frame = None;
        }
        comparison
    }

    fn diverged(&self, trace: &Trace, why: String) -> Replayed {
        Replayed::Diverged {
            frame: self.digest_frame.unwrap_or(trace.frame),
            line: self.line,
            why,
        }
    }

    fn finish_unwound(mut self, text: &str, trace: &Trace) -> Replayed {
        if self.timed
            && let Some(expected) = self.expected
            && (self.line < expected.last_action || self.line > expected.line)
        {
            return self.diverged(trace, "incident occurred at a different input position".to_owned());
        }
        // A panic in accessibility can arrive after the frame was staged.
        // The live arbiter writes that digest before the incident, even
        // though replay never reached the next observation in the driver.
        if let Some(expected) = self.expected.filter(|e| e.line > self.line) {
            let first = self.line;
            let preceding = text
                .lines()
                .enumerate()
                .skip(first)
                .take(expected.line.saturating_sub(first).saturating_sub(1));
            for (i, line) in preceding {
                let mut words = line.split_whitespace();
                words.next();
                if words.next() == Some("obs")
                    && words.next() == Some("frame")
                    && let (Some(number), Some(digest)) = (
                        words.next().and_then(|v| v.parse().ok()),
                        words.next().and_then(|v| u64::from_str_radix(v, 16).ok()),
                    )
                {
                    self.line = i.saturating_add(1);
                    if let Err(why) = self.compare_digest(number, digest, trace.digest) {
                        return self.diverged(trace, why);
                    }
                    break;
                }
            }
        }
        self.finish(trace)
    }

    fn incident_result(&self, actual: Option<(u64, u64, usize)>, expected: Expected) -> Replayed {
        if actual.is_some_and(|(frame, sig, action)| {
            sig == expected.signature && (!self.timed || (frame == expected.frame && action == expected.last_action))
        }) {
            return Replayed::Reproduced {
                signature: expected.signature,
                line: expected.line,
            };
        }
        let why = match actual {
            Some((frame, sig, action)) => format!(
                "expected incident {:016x} at frame {}, got {sig:016x} at frame {frame}, after line {action}",
                expected.signature, expected.frame
            ),
            None if expected.external.is_some() => format!(
                "{} is unavailable in headless replay",
                expected.external.unwrap_or_default()
            ),
            None => format!(
                "expected incident {:016x} was absent at its recorded position",
                expected.signature
            ),
        };
        Replayed::Diverged {
            frame: expected.frame,
            line: expected.line,
            why,
        }
    }

    fn finish(&self, trace: &Trace) -> Replayed {
        // A read of the other kind than the recording's: whatever followed
        // it did not replay the recording.
        if let Some(why) = &trace.misread {
            return self.diverged(trace, why.clone());
        }
        if let Some(result) = &self.result {
            return result.clone();
        }
        let actual = trace.incidents.front().copied();
        match (self.expected, actual) {
            (Some(e), Some(_)) => self.incident_result(actual, e),
            (None, Some((frame, sig, _))) => Replayed::Diverged {
                frame,
                line: self.line,
                why: format!("unexpected incident {sig:016x}"),
            },
            (Some(e), None) if self.timed || e.external.is_some() => self.incident_result(actual, e),
            (_, None) if trace.reads > self.paste => self.diverged(trace, "unrecorded clipboard read".to_owned()),
            (_, None) => Replayed::Clean,
        }
    }
}

pub(super) fn start_frame(number: u64) {
    published(|origin| {
        let mut progress = origin.progress.lock().unwrap_or_else(PoisonError::into_inner);
        progress.frame = number;
        progress.steps = progress.steps.saturating_add(1);
    });
    TRACE.with_borrow_mut(|t| {
        if let Some(t) = t {
            t.frame = number;
        }
    });
}

fn invalid(why: impl Into<String>) -> Replayed {
    Replayed::Diverged {
        frame: 0,
        line: 0,
        why: why.into(),
    }
}

/// Replay a field log in a new headless engine using the app's setup.
///
/// Setup runs on a fresh UI thread, as it does in [crate::run].
pub fn replay<C: FnOnce() -> crate::Element + Clone + 'static>(
    log: &str,
    setup: impl FnOnce() -> C + Send + 'static,
) -> Replayed {
    execute(log, setup, RunOptions::default(), None, || {}).outcome
}

/// Exercise the watchdog with test limits and an engine-start fault.
#[doc(hidden)]
#[cfg(any(test, feature = "testing"))]
pub fn replay_with_watch<C: FnOnce() -> crate::Element + Clone + 'static>(
    log: &str,
    watch: Watch,
    engine_start: impl FnOnce() + Send + 'static,
    setup: impl FnOnce() -> C + Send + 'static,
) -> (Replayed, [Duration; 4]) {
    let result = execute(log, setup, RunOptions::default(), Some(watch), engine_start);
    (result.outcome, result.stalls)
}

fn execute<C: FnOnce() -> crate::Element + Clone + 'static>(
    text: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    options: RunOptions,
    watch: Option<Watch>,
    engine_start: impl FnOnce() + Send + 'static,
) -> Playback {
    if active() {
        return Playback::with_outcome(invalid("cannot start a replay from its UI thread"));
    }
    let (log, origins) = match origins_from(text) {
        Ok(parsed) => parsed,
        Err(why) => return Playback::with_outcome(invalid(why)),
    };
    let watch = watch.unwrap_or_else(|| Watch::for_log(&log));
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    // Taken before its thread starts: every way out of here ends it.
    let _ended = Ended(Arc::clone(&origins));
    let text = text.to_owned();
    let ui_origin = Arc::clone(&origins);
    let (send, recv) = mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("gui replay".to_owned())
        .stack_size(crate::layout::STACK)
        .spawn(move || {
            // This thread is the replay's: its clock and seed, and those of
            // the jobs it spawns, are the replay's, and no other thread's.
            Member(Some(Arc::clone(&ui_origin))).enter();
            let epoch = ui_origin.epoch;
            // An observed schedule has no frame sample until its first grant.
            if log.observed.is_empty() {
                crate::clock::script_fresh(ui_origin.time());
            }
            crate::clock::set_wall_epoch(epoch);
            PUBLISHER.with_borrow_mut(|slot| *slot = Some(ui_origin));
            engine_start();
            if cancelled() {
                return;
            }
            send.send(session(&text, log, setup, options)).ok();
        });
    if let Err(err) = spawned {
        return Playback::with_outcome(invalid(err.to_string()));
    }
    watch_result(&recv, &origins, watch)
}

fn watch_result(recv: &mpsc::Receiver<Playback>, origin: &Origins, watch: Watch) -> Playback {
    let mut previous = Progress::default();
    let mut tick = Instant::now();
    let mut stall = Duration::ZERO;
    let mut stalls = [Duration::ZERO; 4];
    loop {
        match recv.recv_timeout(POLL) {
            Ok(mut playback) => {
                playback.stalls = stalls;
                return playback;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Playback::with_outcome(invalid("replay UI failed"));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        let current = *origin.progress.lock().unwrap_or_else(PoisonError::into_inner);
        stall = if current == previous {
            stall.saturating_add(now.saturating_duration_since(tick).min(POLL.saturating_mul(2)))
        } else {
            Duration::ZERO
        };
        tick = now;
        previous = current;
        if let Some(maximum) = stalls.get_mut(current.phase.slot()) {
            *maximum = (*maximum).max(stall);
        }
        let Progress { frame, line, phase, .. } = current;
        let at = match phase {
            WatchPhase::Engine if stall >= watch.backstop => {
                origin.cancelled.store(true, Ordering::Release);
                let mut result = Playback::with_outcome(Replayed::Starved {
                    frame,
                    line,
                    waited: stall,
                });
                result.stalls = stalls;
                return result;
            }
            WatchPhase::Engine => continue,
            WatchPhase::Setup => Stuck::Setup,
            WatchPhase::Line => Stuck::Turn,
            WatchPhase::Mail { site, nth } => Stuck::Mail { site, nth },
        };
        if stall >= watch.window {
            origin.cancelled.store(true, Ordering::Release);
            let frame = if at == Stuck::Setup { 0 } else { frame };
            let mut result = Playback::with_outcome(Replayed::Hung { frame, line, at });
            result.stalls = stalls;
            return result;
        }
    }
}

fn origins_from(text: &str) -> Result<(InputLog, Arc<Origins>), String> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let magic = lines.next();
    if magic == Some(V3_MAGIC)
        && lines.any(|line| line.split_once(' ').is_some_and(|(_, body)| body.starts_with("obs ")))
    {
        return Err("log format 3 predates UI turn samples; record it again".to_owned());
    }
    let log = InputLog::parse(text)?;
    let setup = match log.observed.first() {
        None => 0,
        Some(turn) if magic == Some(FIELD_MAGIC) && turn.what == Observation::Turn && turn.after == 0 => {
            Duration::try_from_secs_f64(turn.at)
                .ok()
                .and_then(|time| time.as_nanos().try_into().ok())
                .ok_or("invalid setup turn time")?
        }
        _ => return Err("recorded field log must start with the setup turn".to_owned()),
    };
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    let mut epoch = crate::clock::script_epoch();
    if let Some(facts) = &log.field {
        for line in &facts.header {
            if let Some(value) = line.strip_prefix("seed ") {
                seed = value.parse().map_err(|_| "invalid seed")?;
            }
            if let Some(wall) = line.strip_prefix("wall ") {
                let nanos = wall.parse::<u128>().map_err(|_| "invalid wall epoch")?;
                let secs = u64::try_from(nanos / 1_000_000_000).map_err(|_| "wall epoch out of range")?;
                let sub = u32::try_from(nanos % 1_000_000_000).map_err(|_| "wall epoch out of range")?;
                epoch = UNIX_EPOCH
                    .checked_add(Duration::new(secs, sub))
                    .ok_or("wall epoch out of range")?;
            }
        }
    }
    Ok((
        log,
        Arc::new(Origins {
            id: SESSION.fetch_add(1, Ordering::Relaxed),
            seed,
            epoch,
            now: AtomicU64::new(setup),
            progress: Mutex::new(Progress::default()),
            cancelled: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        }),
    ))
}

fn prepare(log: &InputLog) -> Result<(Trace, bool), String> {
    if !log.header.scale.is_finite() || log.header.scale <= 0.0 {
        return Err("invalid window scale".to_owned());
    }
    let mut env_differs = false;
    if let Some(facts) = &log.field {
        if facts.lossy || facts.truncated {
            return Err(if facts.lossy {
                "lossy report"
            } else {
                "truncated report"
            }
            .to_owned());
        }
        for line in &facts.header {
            if let Some(env) = line.strip_prefix("env ")
                && u64::from_str_radix(env, 16).ok() != Some(super::environment())
            {
                env_differs = true;
            }
        }
    }
    let mut trace = Trace::default();
    let mut clipboard_bytes = 0_usize;
    for event in &log.events {
        if let Event::Told(Told::Paste { len, text }) = &event.event {
            clipboard_bytes = clipboard_bytes.saturating_add(len.unwrap_or(0));
            if clipboard_bytes > super::CAP {
                return Err("clipboard length exceeds the field log cap".to_owned());
            }
            trace
                .clipboard
                .push_back(Clip::Text(text.clone().or_else(|| len.map(|len| "x".repeat(len)))));
        }
        if let Event::Told(Told::PasteImage(image)) = &event.event {
            clipboard_bytes = clipboard_bytes.saturating_add(image.as_ref().map_or(0, |i| i.len));
            if clipboard_bytes > super::CAP {
                return Err("clipboard length exceeds the field log cap".to_owned());
            }
            // A MIME type the clipboard can give, else none: a log names
            // only the two `Image` carries.
            trace.clipboard.push_back(Clip::Image(image.as_ref().and_then(|i| {
                let mime = ["image/png", "image/jpeg"].into_iter().find(|m| *m == i.mime)?;
                Some(crate::clipboard::Image {
                    bytes: i.bytes.clone()?,
                    mime,
                })
            })));
        }
        if let Event::Told(Told::PasteFiles(files)) = &event.event {
            trace.clipboard.push_back(Clip::Files(files.clone()));
        }
    }
    Ok((trace, env_differs))
}

fn session<C: FnOnce() -> crate::Element + Clone + 'static>(
    text: &str,
    log: InputLog,
    setup: impl FnOnce() -> C,
    options: RunOptions,
) -> Playback {
    let (trace, env_differs) = match prepare(&log) {
        Ok(prepared) => prepared,
        Err(why) => return Playback::with_outcome(invalid(why)),
    };
    let mut driver = Driver::new(text, &log);
    TRACE.with_borrow_mut(|t| *t = Some(trace));
    super::enter(None);
    if !log.observed.is_empty() {
        crate::mailbox::order_sender_ends();
    }
    // A live app terminates the UI thread after the turn has reported
    // its first panic. Stop at the same boundary and keep the report.
    let outcome = crate::engine::attempt(|| {
        let mut scenario =
            Scenario::field_replay(setup, options, log.header.size, log.header.scale).map_err(|e| e.to_string())?;
        let (played, heap) = crate::heap::measure(|| crate::compositor::replay::play(&mut scenario, &log, &mut driver));
        TRACE.with_borrow_mut(|t| {
            if let Some(t) = t {
                t.work.allocations = heap.map(|heap| heap.allocations);
            }
        });
        played
    });
    let trace = TRACE.with_borrow_mut(Option::take).unwrap_or_default();
    phase(WatchPhase::Engine);
    let mut result = match outcome {
        Ok(Ok(())) => driver.finish(&trace),
        Ok(Err(why)) => driver.diverged(&trace, why),
        Err(failure) => {
            failure.dismiss();
            if trace.incidents.is_empty() {
                invalid("replay failed outside a UI turn")
            } else {
                driver.finish_unwound(text, &trace)
            }
        }
    };
    if env_differs && let Replayed::Diverged { why, .. } = &mut result {
        why.push_str("; env differs: fonts or locale");
    }
    Playback {
        outcome: result,
        stalls: [Duration::ZERO; 4],
        timings: trace.timings,
        #[cfg(test)]
        digests: trace.digests,
        work: trace.work,
    }
}

fn is_schedule(line: &str) -> bool {
    line.trim()
        .split_once(' ')
        .is_some_and(|(stamp, body)| stamp.parse::<f64>().is_ok() && body.starts_with("obs "))
}

fn is_event(line: &str) -> bool {
    line.trim().split_once(' ').is_some_and(|(stamp, body)| {
        stamp.parse::<f64>().is_ok()
            && !["obs ", "incident ", "incident-count ", "report "]
                .iter()
                .any(|prefix| body.starts_with(prefix))
    })
}

/// Outcome of one reduction attempt against the incident signature.
#[derive(Debug, PartialEq, Eq)]
pub enum Trial {
    /// The candidate recording reproduced the requested incident.
    Reproduced,
    /// The candidate completed with a different outcome.
    Other,
    /// The attempt could not classify the candidate and retains the reason.
    Unresolved(String),
}

/// Explanation of a reduction attempt that could not classify a candidate.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unresolved {
    /// Index of the reduction attempt.
    pub trial: usize,
    /// Reason the attempt could not decide whether the incident reproduced.
    pub why: String,
}

impl std::fmt::Display for Unresolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "minimization unresolved at trial {}: {}", self.trial, self.why)
    }
}

impl std::error::Error for Unresolved {}

/// Minimize a reproducing log, trying the synthesized schedule before
/// removing chunks of inputs. The predicate must require the same incident.
pub fn minimize(log: &str, mut predicate: impl FnMut(&str) -> Trial) -> Result<String, Unresolved> {
    let mut trial = 0_usize;
    let mut reproduces = |candidate: &str| {
        trial = trial.saturating_add(1);
        let outcome = match predicate(candidate) {
            Trial::Unresolved(_) => predicate(candidate),
            outcome => outcome,
        };
        match outcome {
            Trial::Reproduced => Ok(true),
            Trial::Other => Ok(false),
            Trial::Unresolved(why) => Err(Unresolved { trial, why }),
        }
    };
    let free: String = log
        .lines()
        .filter(|line| !is_schedule(line))
        .flat_map(|line| [line, "\n"])
        .collect();
    let timed = !reproduces(&free)?;
    let mut lines: Vec<&str> = if timed { log } else { free.as_str() }.lines().collect();
    let mut granularity = 2;
    loop {
        let count = lines.iter().filter(|line| is_event(line)).count();
        if count == 0 {
            break;
        }
        let width = count.div_ceil(granularity);
        let mut removed = false;
        for start in (0..count).step_by(width) {
            let range = start..start.saturating_add(width);
            let mut index = 0_usize;
            let candidate: Vec<_> = lines
                .iter()
                .copied()
                .filter(|line| {
                    if !is_event(line) {
                        return true;
                    }
                    let keep = !range.contains(&index);
                    index = index.saturating_add(1);
                    keep
                })
                .collect();
            let text: String = candidate.iter().flat_map(|line| [*line, "\n"]).collect();
            if reproduces(&text)? {
                lines = candidate;
                granularity = granularity.saturating_sub(1).max(2);
                removed = true;
                break;
            }
        }
        if !removed {
            if granularity >= count {
                break;
            }
            granularity = granularity.saturating_mul(2).min(count);
        }
    }
    let mut result = if timed { "# timed\n".to_owned() } else { String::new() };
    result.extend(lines.into_iter().flat_map(|line| [line, "\n"]));
    Ok(result)
}

struct Playback {
    stalls: [Duration; 4],
    outcome: Replayed,
    timings: Vec<Duration>,
    #[cfg(test)]
    digests: Vec<(u64, u64)>,
    work: Work,
}

impl Playback {
    fn with_outcome(outcome: Replayed) -> Self {
        Self {
            outcome,
            stalls: [Duration::ZERO; 4],
            timings: Vec::new(),
            #[cfg(test)]
            digests: Vec::new(),
            work: Work::default(),
        }
    }

    fn print_bench(&mut self) {
        let frames = self.timings.len();
        self.timings.sort_unstable();
        let p95 = self
            .timings
            .get(frames.saturating_mul(95).div_ceil(100).saturating_sub(1));
        if let Some(p95) = p95 {
            println!("frames {frames}, main-frame p95 {:.3} ms", p95.as_secs_f64() * 1e3);
        }
        if let Some(allocations) = self.work.allocations.filter(|_| self.work.events > 0) {
            let average = crate::convert::u64_to_f64(allocations) / crate::convert::u64_to_f64(self.work.events);
            println!(
                "{average:.2} allocations per input event ({allocations} across {})",
                self.work.events
            );
        }
    }
}

/// The app owns a once-callable setup. Restart its executable for every
/// candidate so each trial runs that same setup in a fresh process.
fn reproduces_in_child(log: &str, signature: u64) -> Trial {
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(err) => return Trial::Unresolved(err.to_string()),
    };
    let mut command = Command::new(executable);
    command
        .args(std::env::args_os().skip(1))
        .env("GUI_REPLAY", "-")
        .env_remove("GUI_REPLAY_TO")
        .env_remove("GUI_REPLAY_BENCH");
    trial(&mut command, log, signature)
}

fn trial(command: &mut Command, log: &str, signature: u64) -> Trial {
    trial_with_backstop(
        command,
        log,
        signature,
        BACKSTOP.saturating_add(Duration::from_secs(10)),
    )
}

fn trial_with_backstop(command: &mut Command, log: &str, signature: u64, budget: Duration) -> Trial {
    run_trial(command, log, signature, budget).unwrap_or_else(|err| Trial::Unresolved(err.to_string()))
}

fn run_trial(command: &mut Command, log: &str, signature: u64, budget: Duration) -> io::Result<Trial> {
    let deadline = Instant::now()
        .checked_add(budget)
        .ok_or_else(|| io::Error::other("replay deadline out of range"))?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = child.stdin.take().ok_or_else(|| io::Error::other("no replay stdin"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("no replay stdout"))?;
    let candidate = log.to_owned();
    let (send, recv) = mpsc::sync_channel(1);
    let io_worker = std::thread::Builder::new()
        .name("gui replay trial I/O".to_owned())
        .spawn(move || {
            let written = input.write_all(candidate.as_bytes());
            drop(input);
            send.send(written.and_then(|()| io::read_to_string(stdout))).ok();
        });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if io_worker.is_ok() && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            result => {
                child.kill().ok();
                child.wait().ok();
                return match result {
                    Ok(_) => Ok(Trial::Unresolved("child exceeded the trial backstop".to_owned())),
                    Err(err) => Err(err),
                };
            }
        }
    };
    let stdout = recv
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(io::Error::other)??;
    let prefix = format!("reproduced {signature:016x} at line ");
    Ok(match stdout.lines().last() {
        Some(line) if status.success() && line.starts_with(&prefix) => Trial::Reproduced,
        Some(line) if status.code() == Some(2) && line.starts_with("starved at frame ") => {
            Trial::Unresolved(line.to_owned())
        }
        Some(line) if status.success() && (line == "clean" || line.starts_with("reproduced ")) => Trial::Other,
        Some(line)
            if status.code() == Some(1) && (line.starts_with("diverged at frame ") || line.starts_with("hung in ")) =>
        {
            Trial::Other
        }
        _ => Trial::Unresolved(format!("child exited {status} without a classified outcome")),
    })
}

fn new_file(path: &Path, text: &str) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(text.as_bytes())
}

fn export(spec: &str, log: &str, outcome: &Replayed) -> io::Result<()> {
    let (mode, path) = spec
        .split_once(':')
        .ok_or_else(|| io::Error::other("expected min|test|seed|bench:<path>"))?;
    let path = Path::new(path);
    if mode == "bench" {
        return new_file(path, log);
    }
    if !matches!(mode, "min" | "test" | "seed") {
        return Err(io::Error::other("expected min|test|seed|bench:<path>"));
    }
    let Replayed::Reproduced { signature, .. } = outcome else {
        return Err(io::Error::other("only a reproduced incident can be minimized"));
    };
    let log = minimize(log, |candidate| reproduces_in_child(candidate, *signature)).map_err(io::Error::other)?;
    if mode != "test" {
        return new_file(path, &log);
    }
    if path.extension().is_none_or(|ext| ext != "rs") {
        return Err(io::Error::other("test output must have a .rs extension"));
    }
    let fixture = path.with_extension("log");
    let name = fixture
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::other("invalid fixture filename"))?;
    let test = format!(
        "// field: {signature:016x}\n#[test]\nfn field_{signature:016x}() {{\n    let result = gui::field::replay(include_str!({name:?}), super::setup);\n    assert_eq!(result, gui::field::Replayed::Clean);\n}}\n"
    );
    new_file(&fixture, &log)?;
    let result = new_file(path, &test);
    if result.is_err() {
        std::fs::remove_file(fixture).ok();
    }
    result
}

pub(crate) fn run_replay<C: FnOnce() -> crate::Element + Clone + 'static>(
    path: OsString,
    setup: impl FnOnce() -> C + Send + 'static,
    options: RunOptions,
) -> ! {
    let path = Path::new(&path);
    let result = if path == Path::new("-") {
        io::read_to_string(io::stdin())
    } else {
        std::fs::read_to_string(path)
    };
    let outcome = match result {
        Ok(text) => {
            let mut playback = execute(&text, setup, options, None, || {});
            if std::env::var_os("GUI_REPLAY_BENCH").is_some() {
                playback.print_bench();
            }
            if matches!(playback.outcome, Replayed::Starved { .. }) {
                std::process::exit(print_outcome(&playback.outcome));
            }
            if let Ok(destination) = std::env::var("GUI_REPLAY_TO")
                && let Err(err) = export(&destination, &text, &playback.outcome)
            {
                if err.get_ref().is_some_and(|err| err.is::<Unresolved>()) {
                    eprintln!("{err}");
                    std::process::exit(2);
                }
                eprintln!("field replay output: {err}");
                std::process::exit(1);
            }
            playback.outcome
        }
        Err(err) => invalid(err.to_string()),
    };
    std::process::exit(print_outcome(&outcome));
}

fn print_outcome(outcome: &Replayed) -> i32 {
    match outcome {
        Replayed::Hung { frame, line, at } => {
            println!("hung in {at} at frame {frame} (line {line})");
            1
        }
        Replayed::Starved { frame, line, waited } => {
            println!(
                "starved at frame {frame} (line {line}) after {:.3}s",
                waited.as_secs_f64()
            );
            2
        }
        Replayed::Diverged { frame, line, why } => {
            println!("diverged at frame {frame} (line {line}): {why}");
            1
        }
        Replayed::Clean => {
            println!("clean");
            0
        }
        Replayed::Reproduced { signature, line } => {
            println!("reproduced {signature:016x} at line {line}");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::{Signal, div, prelude::*};

    #[cfg(debug_assertions)]
    #[test]
    fn cold_phase_preserves_live_replay_progress() {
        let playback = execute(
            "gui-input-log 3\nwindow 100 100 1\n",
            || || div().into_element(),
            RunOptions::default(),
            None,
            || {
                let origin = origins().expect("active replay");
                let observed = || origin.progress.lock().expect("replay progress").phase;
                phase(WatchPhase::Setup);
                assert_eq!(observed(), WatchPhase::Setup);
                {
                    let _cold = crate::engine::ColdFrame::begin();
                    phase(WatchPhase::Line);
                }
                assert_eq!(observed(), WatchPhase::Setup);
                phase(WatchPhase::Engine);
            },
        );
        assert_eq!(playback.outcome, Replayed::Clean);
    }

    /// Clipboard reads replay in their recorded order, text and image as
    /// one: reading the image a recording read after its text diverges.
    #[test]
    fn clipboard_reads_out_of_recorded_order_diverge() {
        TRACE.with_borrow_mut(|t| {
            *t = Some(Trace {
                clipboard: [Clip::Text(Some("a".to_owned())), Clip::Image(None)].into(),
                ..Trace::default()
            });
        });
        assert_eq!(read_paste_image(), Some(None));
        assert_eq!(read_paste(), Some(None));
        let misread = TRACE.with_borrow_mut(|t| t.take().and_then(|t| t.misread));
        assert_eq!(
            misread.as_deref(),
            Some("clipboard read 1 asked for image, the recording read text")
        );
    }

    /// A replay's clock and seed reach the replay's own threads (its UI
    /// thread and the jobs that thread spawns, class 23) and no other thread
    /// of the process (issue 979): a test running beside a replay reads its
    /// own clock, not the replay's.
    #[test]
    fn a_replays_clock_reaches_only_its_own_threads() {
        type Seen = (Option<u64>, bool, u64);
        let probe_seen = || {
            (
                origins().map(|o| o.id),
                crate::clock::scripted(),
                crate::random::origin(),
            )
        };
        let (go, wait) = mpsc::sync_channel::<()>(0);
        let (done, finished) = mpsc::sync_channel::<()>(0);
        // A thread of the process that is not the replay's: it reads the
        // clock while the replay runs.
        let outsider = std::thread::spawn(move || {
            wait.recv().ok();
            let seen: Seen = probe_seen();
            done.send(()).ok();
            seen
        });
        let job_seen = Arc::new(Mutex::new(None));
        let worker_seen = Arc::new(Mutex::new(None));
        let ui_seen = Arc::new(Mutex::new(None));
        let (job, worker, ui) = (Arc::clone(&job_seen), Arc::clone(&worker_seen), Arc::clone(&ui_seen));
        let playback = execute(
            "gui-input-log 3\nwindow 100 100 1\nseed 7\n",
            move || {
                let (send, recv) = mpsc::sync_channel(1);
                let task = crate::spawn(move |_| send.send(probe_seen()).ok(), |_| {});
                *job.lock().expect("job sample") = Some(recv.recv_timeout(Duration::from_secs(3)).expect("job"));
                // A list's view worker runs the app's `keep` (review r1 T1).
                let (send, recv) = mpsc::sync_channel(1);
                let list = crate::ListState::new(24.0);
                let views = crate::list::Views::new(&list, crate::list::View::identity(1), |_| {});
                let rows = crate::reactive::Collection::new([1_u32]);
                views.spawn(
                    rows.snapshot(),
                    |v| u64::from(*v),
                    move |_| {
                        send.try_send(probe_seen()).ok();
                        true
                    },
                    None::<fn(&u32, &u32) -> std::cmp::Ordering>,
                );
                *worker.lock().expect("worker sample") =
                    Some(recv.recv_timeout(Duration::from_secs(3)).expect("worker"));
                *ui.lock().expect("ui sample") = Some(probe_seen());
                move || {
                    let _kept = (&task, &views, &list);
                    div().into_element()
                }
            },
            RunOptions::default(),
            None,
            move || {
                go.send(()).ok();
                finished.recv().ok();
            },
        );
        assert_eq!(playback.outcome, Replayed::Clean);
        let outsider = outsider.join().expect("outsider");
        let ui = ui_seen.lock().expect("ui sample").expect("setup ran");
        let job = job_seen.lock().expect("job sample").expect("job ran");
        let worker = worker_seen.lock().expect("worker sample").expect("worker ran");
        assert!(
            ui.0.is_some() && ui.1,
            "the replay UI thread reads the replay's clock: {ui:?}"
        );
        assert_eq!(ui.2, 7, "and its seed");
        assert_eq!(job, ui, "a job the replay spawned reads the replay's clock and seed");
        assert_eq!(
            worker, ui,
            "a list's view worker the replay started reads the replay's clock and seed"
        );
        assert_eq!(outsider.0, None, "another thread sees no replay");
        assert!(!outsider.1, "another thread's clock is not scripted by the replay");
        // This thread is not the replay's either: the process's own seed.
        assert_eq!(
            outsider.2,
            crate::random::origin(),
            "another thread draws from the process's own seed"
        );
    }

    /// What a job reads once released: its replay's id, whether the clock
    /// is scripted, and the seed it draws from.
    fn late_job_reads(setup_panics: bool) -> (Option<u64>, bool, u64) {
        let (release, wait) = mpsc::channel::<()>();
        let (report, result) = mpsc::channel();
        let outcome = replay("gui-input-log 3\nwindow 100 100 1\nseed 7\n", move || {
            let (ready, started) = mpsc::channel();
            let task = crate::spawn(
                move |_| {
                    ready.send(()).ok();
                    wait.recv_timeout(Duration::from_secs(10)).ok();
                    report
                        .send((
                            origins().map(|o| o.id),
                            crate::clock::scripted(),
                            crate::random::origin(),
                        ))
                        .ok();
                },
                |()| {},
            );
            started.recv_timeout(Duration::from_secs(3)).expect("job started");
            assert!(!setup_panics, "the app's setup panics");
            move || {
                let _kept = &task;
                div().into_element()
            }
        });
        if !setup_panics {
            assert_eq!(outcome, Replayed::Clean);
        }
        release.send(()).ok();
        result.recv_timeout(Duration::from_secs(3)).expect("job answered")
    }

    /// A job that outlives its replay (released after `replay` returned)
    /// reads the process's clock and seed: a replay's membership ends with
    /// it (issue 990). Inside the replay it read the replay's
    /// (`a_replays_clock_reaches_only_its_own_threads`).
    #[test]
    fn a_job_that_outlives_its_replay_reads_the_process_clock() {
        let late = late_job_reads(false);
        assert_eq!(
            late,
            (None, false, crate::random::origin()),
            "a job released after its replay returned reads no replay"
        );
    }

    /// The same when the replay ends by the app's setup panicking.
    #[test]
    fn a_job_that_outlives_a_replay_whose_setup_panicked_reads_the_process_clock() {
        let late = late_job_reads(true);
        assert_eq!(
            late,
            (None, false, crate::random::origin()),
            "a job released after its panicked replay returned reads no replay"
        );
    }

    #[test]
    fn engine_start_stall_is_not_a_hang() {
        let log = "gui-input-log 3\nwindow 100 100 1\n";
        let outcome = execute(
            log,
            || || div().into_element(),
            RunOptions::default(),
            None,
            || {
                std::thread::sleep(Duration::from_secs(6));
            },
        );
        assert_eq!(outcome.outcome, Replayed::Clean);
        let short = Watch {
            window: Duration::from_millis(300),
            backstop: Duration::from_secs(30),
        };
        let (outcome, _) = replay_with_watch(
            log,
            short,
            || std::thread::sleep(Duration::from_millis(650)),
            || || div().into_element(),
        );
        assert_eq!(outcome, Replayed::Clean);
    }

    #[test]
    fn trial_kills_a_child_that_never_consumes_its_input() {
        const CHILD: &str = "GUI_TRIAL_TIMEOUT_CHILD";
        if std::env::var_os(CHILD).is_some() {
            loop {
                std::thread::park();
            }
        }
        let mut command = Command::new(std::env::current_exe().expect("test program"));
        command
            .args([
                "--exact",
                "field::replay::tests::trial_kills_a_child_that_never_consumes_its_input",
            ])
            .env(CHILD, "1");
        let start = Instant::now();
        assert!(matches!(
            trial_with_backstop(&mut command, &"x".repeat(2 << 20), 0, Duration::from_millis(300)),
            Trial::Unresolved(_)
        ));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn engine_starvation_prints_a_distinct_cli_status() {
        const CHILD: &str = "GUI_STARVED_STATUS_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let (outcome, _) = replay_with_watch(
                "gui-input-log 3\nwindow 100 100 1\n",
                Watch {
                    window: Duration::from_millis(300),
                    backstop: Duration::from_millis(500),
                },
                || std::thread::sleep(Duration::from_secs(2)),
                || || div().into_element(),
            );
            std::process::exit(print_outcome(&outcome));
        }
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "field::replay::tests::engine_starvation_prints_a_distinct_cli_status",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("watchdog process");
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stdout).contains("starved at frame 0 (line 0) after "));
    }

    #[test]
    fn generated_input_has_identical_outcomes_and_digests() {
        crate::testing::run_seeded(4, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let mut log = format!("gui-input-log 3\nplatform other\nwindow 100 100 1\nseed {seed}\nwall 0\n");
            for step in 0..12 {
                let at = step * 17;
                let (x, y) = (rng.below(125), rng.below(125));
                writeln!(log, "{at} move {x} {y}\n{at} down\n{at} up").expect("log");
            }
            let busy = Duration::from_millis(rng.below(51));
            let setup = move || {
                let rows = Signal::new(1_u64);
                move || {
                    div()
                        .size(100.0)
                        .on_click(move |_| {
                            let start = Instant::now();
                            while start.elapsed() < busy {
                                std::hint::spin_loop();
                            }
                            rows.set(1 + crate::random::below(8));
                        })
                        .child(crate::component::each(
                            move || (0..rows.get()).collect(),
                            |index| *index,
                            |_| div().size(4.0),
                        ))
                        .into_element()
                }
            };
            let a = execute(&log, setup, RunOptions::default(), None, || {});
            let b = execute(&log, setup, RunOptions::default(), None, || {});
            assert_eq!(a.outcome, Replayed::Clean);
            assert_eq!(a.outcome, b.outcome);
            assert!(a.digests.len() > 10);
            assert_eq!(a.digests, b.digests);
        });
    }

    #[test]
    fn generated_recorded_turns_keep_the_last_granted_frame_time() {
        crate::testing::run_seeded(8, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let start = 950 + rng.below(1000);
            let grant = start + 10;
            let present = start + 20 + rng.below(20);
            let press = present + 5;
            let setup_delay = press + 1 - start;
            let down_turn = press + 2 + rng.below(20);
            let up_turn = down_turn + 1;
            let timer = 2 + rng.below(5);
            let next = up_turn + 1;
            let next_turn = up_turn + timer + rng.below(10);
            let frame = 1 + rng.below(1000);
            let newer = frame + 1;
            let log = format!(
                "gui-input-log 4\nplatform other\nwindow 100 100 1\nseed {seed}\nwall 0\n\
                 {start} obs turn\n{grant} obs turn\n{grant} obs grant {present}\n{grant} obs commit\n\
                 {grant} obs drawn {frame} {present}\n{press} obs seen {frame}\n\
                 {} obs turn\n{press} move 10 10\n{press} obs drawn {newer} {press}\n\
                 {down_turn} obs turn\n{press} down\n\
                 {up_turn} obs turn\n{press} up\n{next_turn} obs turn\n{next} obs grant {}\n{next_turn} obs commit\n\
                 {} obs turn\n",
                press - 1,
                next_turn + 8,
                next_turn + 1,
            );
            let observe = |log: &str| recorded_turn_samples(log, setup_delay, timer);
            let expected = [
                (start * 1_000_000, 0),
                (down_turn * 1_000_000, present * 1_000_000),
                (up_turn * 1_000_000, present * 1_000_000),
                (next_turn * 1_000_000, present * 1_000_000),
            ];
            let (outcome, samples) = observe(&log);
            assert_eq!(outcome, Replayed::Clean, "{log}");
            assert_eq!(samples, expected, "{log}");

            for (turn, stamp) in [(down_turn, press), (next_turn, next)] {
                let broken = log.replace(&format!("{turn} obs turn\n"), &format!("{stamp} obs turn\n"));
                let (outcome, samples) = observe(&broken);
                assert_eq!(outcome, Replayed::Clean, "{broken}");
                assert_ne!(samples, expected, "substituting a producer stamp must change the trace");
            }
        });
    }

    #[test]
    fn generated_recovery_turns_flush_held_drag_moves() {
        use crate::events::DragPhase;

        crate::testing::run_seeded(8, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let divert = 30 + rng.below(30);
            let restore = divert + 10 + rng.below(30);
            let log = format!(
                "gui-input-log 4\nplatform other\nwindow 100 100 1\nseed {seed}\nwall 0\n\
                 0 obs turn\n1 obs turn\n0 resize 100 100 1\n2 obs turn\n1 obs grant 3\n3 obs commit\n\
                 5 obs turn\n4 move 10 10\n7 obs turn\n6 down\n8 move 35 10\n\
                 {divert} obs turn\n9 obs diverted\n{} move 65 10\n{restore} obs turn\n{} obs restored\n",
                divert + 1,
                divert + 2,
            );
            let run = |log: &str| {
                let trace = Arc::new(Mutex::new(Vec::new()));
                let replayed = replay(log, {
                    let trace = Arc::clone(&trace);
                    move || {
                        move || {
                            div()
                                .size(100.0)
                                .on_drag(move |drag| {
                                    if matches!(drag.phase, DragPhase::Start | DragPhase::Move) {
                                        trace
                                            .lock()
                                            .expect("drag trace")
                                            .push((drag.window_position.0, crate::clock::current_nanos()));
                                    }
                                })
                                .into_element()
                        }
                    }
                });
                assert_eq!(replayed, Replayed::Clean, "{log}");
                trace.lock().expect("drag trace").clone()
            };
            let expected = [
                (10.0, 7_000_000),
                (35.0, divert * 1_000_000),
                (65.0, restore * 1_000_000),
            ];
            assert_eq!(run(&log), expected, "{log}");
            for turn in [divert, restore] {
                let unpinned = log.replace(&format!("{turn} obs turn\n"), "");
                assert_ne!(run(&unpinned), expected, "the held move must read its handoff's turn");
            }
        });
    }

    fn recorded_turn_samples(log: &str, setup_delay: u64, timer: u64) -> (Replayed, Vec<(u64, u64)>) {
        let samples = Arc::new(Mutex::new(Vec::new()));
        let outcome = replay(log, {
            let samples = Arc::clone(&samples);
            move || {
                samples
                    .lock()
                    .expect("setup sample")
                    .push((crate::clock::current_nanos(), 0));
                let setup_samples = Arc::clone(&samples);
                crate::clock::after(Duration::from_millis(setup_delay), move || {
                    setup_samples
                        .lock()
                        .expect("setup timer sample")
                        .push((crate::clock::current_nanos(), crate::clock::frame_nanos()));
                });
                move || {
                    let samples = Arc::clone(&samples);
                    div()
                        .size(100.0)
                        .on_click(move |_| {
                            let read = || (crate::clock::current_nanos(), crate::clock::frame_nanos());
                            samples.lock().expect("samples").push(read());
                            let samples = Arc::clone(&samples);
                            crate::clock::after(Duration::from_millis(timer), move || {
                                samples.lock().expect("samples").push(read());
                            });
                        })
                        .into_element()
                }
            }
        });
        let samples = samples.lock().expect("samples").clone();
        (outcome, samples)
    }
}
