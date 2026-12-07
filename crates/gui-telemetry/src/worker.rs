//! The one thread that collects and sends.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gui::inspect::{FrameReport, Spread};
use serde_json::{Map, Value, json};

use crate::incidents::Incidents;
use crate::rum::{LONG_TASK, Request, Rum, SOURCE, uuid};
use crate::{Config, INPUT_INTERVAL, epoch_millis};

const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// The first send after the start, so a short run still reports its frames.
const FIRST: Duration = Duration::from_secs(5);
/// Most logs kept for a retry; the oldest go first.
pub(crate) const KEEP: usize = 1000;
/// Logs per request (Datadog takes 1000 and 5 MB).
const BATCH: usize = 200;
/// Most frames one window keeps.
const WINDOW: usize = 20_000;

/// The numbers of one frame: copied out of its report, with no allocation on the UI thread.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameSample {
    build: Duration,
    layout: Duration,
    paint: Duration,
    vsync: Duration,
    gpu: Option<Duration>,
    setups: u64,
    bindings: u64,
    shaped: u64,
    layout_misses: u64,
    chunks_recorded: u64,
    uploaded_bytes: u64,
    nodes: u64,
    raster_bytes: u64,
    duplicate_keys: u64,
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

impl FrameSample {
    pub(crate) fn read(report: &FrameReport) -> Self {
        Self {
            build: report.timings.build,
            layout: report.timings.layout,
            paint: report.timings.paint,
            vsync: report.timings.vsync,
            gpu: report.drawn.gpu,
            setups: count(report.setups.len()),
            bindings: report.bindings,
            shaped: report.shaped,
            layout_misses: report.layout.misses,
            chunks_recorded: count(report.paint.recorded),
            uploaded_bytes: report.drawn.uploaded,
            nodes: count(report.footprint.nodes),
            raster_bytes: count(report.footprint.raster_bytes()),
            duplicate_keys: count(report.duplicate_keys.len()),
        }
    }

    pub(crate) fn total(&self) -> Duration {
        self.build.saturating_add(self.layout).saturating_add(self.paint)
    }
}

pub(crate) enum Message {
    /// Where the field recorder writes.
    Directory(std::path::PathBuf),
    Frame(FrameSample),
    Event(Map<String, Value>),
    /// What the user did, and when.
    Input(u64, Box<gui::observe::InputSeen>),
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

struct Pending {
    log: Map<String, Value>,
    /// The recorder line it came from, remembered as sent once it is.
    incident: Option<String>,
}

pub(crate) struct Worker {
    config: Config,
    session: String,
    dropped: Arc<AtomicU64>,
    agent: ureq::Agent,
    pending: VecDeque<Pending>,
    frames: Vec<FrameSample>,
    /// Frames past [`WINDOW`] in this window.
    uncounted: u64,
    window: Instant,
    incidents: Option<Incidents>,
    /// `None` when the app gave no RUM application.
    rum: Option<Rum>,
}

impl Worker {
    pub(crate) fn new(config: Config, session: String, dropped: Arc<AtomicU64>) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(SEND_TIMEOUT))
            .build()
            .into();
        let rum = config
            .rum_application
            .clone()
            .map(|application| Rum::new(application, config.app.name, config.app.version, session.clone()));
        let mut worker = Self {
            rum,
            config,
            session,
            dropped,
            agent,
            pending: VecDeque::new(),
            frames: Vec::new(),
            uncounted: 0,
            window: Instant::now(),
            incidents: None,
        };
        let mut log = base("session", "session start");
        log.insert("os".to_owned(), std::env::consts::OS.into());
        log.insert("arch".to_owned(), std::env::consts::ARCH.into());
        log.insert(
            "cpus".to_owned(),
            std::thread::available_parallelism()
                .map_or(0, std::num::NonZero::get)
                .into(),
        );
        log.insert(
            "profile".to_owned(),
            if cfg!(debug_assertions) { "debug" } else { "release" }.into(),
        );
        log.insert("telemetry.version".to_owned(), env!("CARGO_PKG_VERSION").into());
        worker.push(log, None);
        worker
    }

    fn interval(&self) -> Duration {
        if self.config.record_input {
            self.config.interval.min(INPUT_INTERVAL)
        } else {
            self.config.interval
        }
    }

    pub(crate) fn run(mut self, rx: &Receiver<Message>) {
        // The session's start goes out at once: a run that ends soon is still counted.
        self.send(false);
        let mut next = Instant::now().checked_add(self.interval().min(FIRST));
        loop {
            let wait = next.map_or(self.interval(), |at| at.saturating_duration_since(Instant::now()));
            let mut stop = false;
            if !wait.is_zero() {
                match rx.recv_timeout(wait) {
                    Ok(message) => stop = self.take(message),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => stop = true,
                }
            }
            let due = next.is_none_or(|at| Instant::now() >= at);
            if stop || due {
                self.close_window();
                self.collect_incidents();
                self.send(stop);
                next = Instant::now().checked_add(self.interval());
            }
            if stop {
                return;
            }
        }
    }

    /// `true` for the stop.
    fn take(&mut self, message: Message) -> bool {
        match message {
            Message::Directory(directory) => {
                self.incidents = Some(Incidents::new(directory));
                // What an earlier run left, the crash that ended it included, goes out now.
                self.collect_incidents();
                self.send(false);
            }
            Message::Frame(sample) => {
                if sample.total() >= LONG_TASK
                    && let Some(rum) = &mut self.rum
                {
                    rum.long_task(epoch_millis(), sample.total());
                }
                if self.frames.len() < WINDOW {
                    self.frames.push(sample);
                } else {
                    self.uncounted = self.uncounted.saturating_add(1);
                }
            }
            Message::Event(log) => self.push(log, None),
            Message::Input(at, seen) => {
                if let Some(rum) = &mut self.rum {
                    rum.input(at, &seen);
                }
            }
            Message::Stop => return true,
        }
        false
    }

    fn push(&mut self, log: Map<String, Value>, incident: Option<String>) {
        self.pending.push_back(Pending { log, incident });
        while self.pending.len() > KEEP {
            if let Some(key) = self.pending.pop_front().and_then(|p| p.incident)
                && let Some(incidents) = &mut self.incidents
            {
                incidents.forget(&key);
            }
        }
    }

    /// One `frames` log for the frames since the last, when there were any.
    fn close_window(&mut self) {
        let lasted = self.window.elapsed();
        self.window = Instant::now();
        let dropped = self.dropped.swap(0, Ordering::Relaxed);
        if self.frames.is_empty() && dropped == 0 {
            return;
        }
        let mut log = base("frames", "frame timings");
        log.insert("window_ms".to_owned(), (micros(lasted) / 1000).into());
        log.insert(
            "frames".to_owned(),
            count(self.frames.len()).saturating_add(self.uncounted).into(),
        );
        log.insert("messages_dropped".to_owned(), dropped.into());
        let frames = &self.frames;
        let spread = |values: &mut dyn Iterator<Item = Duration>| {
            let s = Spread::of(values);
            json!({ "p50": micros(s.p50), "p95": micros(s.p95), "max": micros(s.max) })
        };
        log.insert(
            "total_us".to_owned(),
            spread(&mut frames.iter().map(FrameSample::total)),
        );
        log.insert("build_us".to_owned(), spread(&mut frames.iter().map(|f| f.build)));
        log.insert("layout_us".to_owned(), spread(&mut frames.iter().map(|f| f.layout)));
        log.insert("paint_us".to_owned(), spread(&mut frames.iter().map(|f| f.paint)));
        log.insert("vsync_us".to_owned(), spread(&mut frames.iter().map(|f| f.vsync)));
        log.insert("gpu_us".to_owned(), spread(&mut frames.iter().filter_map(|f| f.gpu)));
        let over = |limit: u64| count(frames.iter().filter(|f| micros(f.total()) > limit).count());
        log.insert("over_8333us".to_owned(), over(8_333).into());
        log.insert("over_16667us".to_owned(), over(16_667).into());
        let sum = |of: fn(&FrameSample) -> u64| frames.iter().map(of).fold(0, u64::saturating_add);
        log.insert("setups".to_owned(), sum(|f| f.setups).into());
        log.insert("bindings".to_owned(), sum(|f| f.bindings).into());
        log.insert("shaped".to_owned(), sum(|f| f.shaped).into());
        log.insert("layout_misses".to_owned(), sum(|f| f.layout_misses).into());
        log.insert("chunks_recorded".to_owned(), sum(|f| f.chunks_recorded).into());
        log.insert("uploaded_bytes".to_owned(), sum(|f| f.uploaded_bytes).into());
        log.insert("duplicate_keys".to_owned(), sum(|f| f.duplicate_keys).into());
        if let Some(last) = frames.last() {
            log.insert("nodes".to_owned(), last.nodes.into());
            log.insert("raster_bytes".to_owned(), last.raster_bytes.into());
        }
        let usage = gui::process::usage();
        log.insert("resident_bytes".to_owned(), usage.resident.into());
        log.insert("cpu_us".to_owned(), usage.cpu.map(micros).into());
        self.frames.clear();
        self.uncounted = 0;
        self.push(log, None);
    }

    fn collect_incidents(&mut self) {
        let Some(incidents) = &mut self.incidents else { return };
        for (key, log) in incidents.collect() {
            if log.get("incident.kind").is_some()
                && let Some(rum) = &mut self.rum
            {
                let message = log.get("message").and_then(Value::as_str).unwrap_or("incident");
                rum.error(message, Value::Object(log.clone()));
            }
            self.push(log, Some(key));
        }
    }

    fn decorate(&self, log: &Map<String, Value>) -> Value {
        let mut log = log.clone();
        let app = self.config.app;
        log.insert("ddsource".to_owned(), "gui".into());
        log.insert("service".to_owned(), app.name.into());
        log.insert("version".to_owned(), app.version.into());
        log.insert("commit".to_owned(), app.commit.into());
        log.insert("session_id".to_owned(), self.session.clone().into());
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
        Value::Object(log)
    }

    /// Send what is pending; what fails stays for the next time.
    fn send(&mut self, last: bool) {
        let (agent, config) = (&self.agent, &self.config);
        if let Some(rum) = &mut self.rum {
            let token = config.rum_token.as_deref().unwrap_or(&config.token);
            rum.send(last, |request| post(agent, &config.endpoint, token, request));
        }
        let mut sent_incidents = false;
        while !self.pending.is_empty() {
            let take = self.pending.len().min(BATCH);
            let batch: Vec<Value> = self.pending.iter().take(take).map(|p| self.decorate(&p.log)).collect();
            let request = Request {
                path: "logs",
                content_type: "application/json",
                body: Value::Array(batch).to_string().into_bytes(),
            };
            if !post(&self.agent, &self.config.endpoint, &self.config.token, request) {
                break;
            }
            for pending in self.pending.drain(..take) {
                if let (Some(key), Some(incidents)) = (pending.incident, &mut self.incidents) {
                    incidents.sent(key);
                    sent_incidents = true;
                }
            }
        }
        if sent_incidents && let Some(incidents) = &self.incidents {
            incidents.save();
        }
    }
}

/// Whether the intake took `request`.
fn post(agent: &ureq::Agent, endpoint: &str, token: &str, request: Request) -> bool {
    // Logs keep their own source, which their search filters on.
    let source = if request.path == "logs" { "gui" } else { SOURCE };
    agent
        .post(format!("{endpoint}/{}", request.path))
        .query("dd-api-key", token)
        .query("ddsource", source)
        .header("Content-Type", request.content_type)
        .header("DD-EVP-ORIGIN", source)
        .header("DD-EVP-ORIGIN-VERSION", env!("CARGO_PKG_VERSION"))
        .header("DD-REQUEST-ID", uuid())
        .send(&request.body[..])
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_send_keeps_the_logs_bounded() {
        let config = Config::new(gui::field::App::new("a", "1"), "unused")
            .client_token("t")
            .endpoint("http://127.0.0.1:1");
        let mut worker = Worker::new(config, "s".to_owned(), Arc::default());
        for _ in 0..KEEP * 2 {
            worker.push(base("event", "e"), None);
        }
        worker.send(false);
        assert_eq!(worker.pending.len(), KEEP);
    }
}
