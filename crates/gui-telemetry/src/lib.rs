//! Telemetry for gui apps, sent to the toolkit's shared Datadog ([`SHARED_CLIENT_TOKEN`]) unless it is given another.
//!
//! It is on by default (D281): an app that runs through `shadcn::run` sends without a line of its own, and one that
//! manages its own window keeps telemetry until `gui::run_until_closed` returns; the README lists everything sent.
//!
//! ```no_run
//! # fn setup() -> impl FnOnce() -> gui::Element + Clone + 'static { || gui::IntoElement::into_element(gui::div()) }
//! use gui_telemetry::{Config, Telemetry};
//!
//! let telemetry = Telemetry::start(Config::for_app(gui::field::app!()));
//! let options = telemetry.attach(gui::RunOptions::default());
//! let result = gui::run_until_closed("My app", setup, options);
//! drop(telemetry);
//! result?;
//! # Ok::<(), String>(())
//! ```
//!
//! An app opts out with [`Config::enabled`]`(false)`; `GUI_TELEMETRY=off` switches it off whatever the app asks, and a
//! replay (`GUI_REPLAY`) never sends. Without a client token of its own it sends with the shared one, to the shared
//! RUM application ([`SHARED_RUM_APPLICATION`]): the field data that improves the toolkit.
//!
//! When on, the window's frames go to an engine record pool ([`gui::profile::pool`]) the UI thread fills without a
//! lock or an allocation. One worker thread drains it when woken (at most 4 times an active second, never while
//! idle) and folds every frame into 10 s windows: per window a `window` log (the profile of what ran, where and why,
//! per-page spreads, the names the profile uses) and `frames` logs (every frame's record, within the volume share).
//! It spools every log first, then posts it, deflated, to Datadog's logs intake: also the
//! session, the incidents the field recorder wrote (panics, hangs, faults, slow input, duplicate keys, aborts) and
//! app events queued with [`Events::event`]. Given a RUM application ([`Config::rum_application`]) it also posts RUM events: one
//! session per run and view per page visit, slow frames as long tasks and incidents as errors, and what the user does, typed text
//! included ([`Config::record_input`], on by default). The README lists every field and the volume.
//!
//! Nothing here panics. What is not sent stays in the spool (`<directory>/spool`, at most 50 MB) for the next send or
//! the next run, and every drop is counted and sent.

mod dial;
mod encode;
mod incidents;
#[cfg(test)]
mod measure;
mod rum;
mod spool;
#[cfg(test)]
mod testkit;
pub mod trace;
mod volume;
mod wall;
mod window;
mod worker;

use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::worker::{Counters, Message, Worker};

/// The Datadog client token every app built on the toolkit sends with when it has none of its own (D281): the field
/// data of all of them lands in one place, to improve the toolkit. A client token can only send data in, so it being
/// public is accepted.
pub const SHARED_CLIENT_TOKEN: &str = "pub2cf2040362992964cc7b2e2efc783384";
/// The RUM application (`gui-telemetry`, Datadog US1) sessions are filed under when the app gives none (D281).
pub const SHARED_RUM_APPLICATION: &str = "f8804b77-c0df-4d7f-bd0a-81556b2be68e";

/// The environment variable a Datadog **client token** (`pub…`) is read from at run time, unless the app gives one
/// ([`Config::client_token`]). Without either, [`SHARED_CLIENT_TOKEN`].
const TOKEN_VARIABLE: &str = "GUI_TELEMETRY_CLIENT_TOKEN";
/// The environment variable the RUM application id is read from, unless the app gives one
/// ([`Config::rum_application`]). Without one no RUM event is sent.
const RUM_APPLICATION_VARIABLE: &str = "GUI_TELEMETRY_RUM_APPLICATION";
/// The environment variable a separate RUM client token is read from; the logs' token otherwise.
const RUM_TOKEN_VARIABLE: &str = "GUI_TELEMETRY_RUM_TOKEN";
/// Datadog US1 intake for client tokens.
const DATADOG_ENDPOINT: &str = "https://browser-intake-datadoghq.com/api/v2";
/// The longest RUM events and app events wait before they are sent, while the app is active.
const INTERVAL: Duration = Duration::from_secs(5);
/// Most messages queued to the worker before new ones are dropped (and counted): inputs, events and closed windows;
/// frames do not come this way.
const QUEUE: usize = 1024;

/// What to send, and where. Created on, input recording included: switching it off is the app author's choice.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Config {
    app: gui::field::App,
    directory: PathBuf,
    enabled: bool,
    record_input: bool,
    token: String,
    /// The RUM application events are filed under; `None` sends no RUM.
    rum_application: Option<String>,
    /// RUM's own client token; the logs' one when `None`.
    rum_token: Option<String>,
    endpoint: String,
    interval: Duration,
    on_delivery: Option<DeliveryObserver>,
}

/// Whether what is sent arrives ([`Config::on_delivery`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Delivery {
    /// A send failed: why, without the token. What it held stays in the spool to be sent again, unless the intake
    /// refused it for good (400, 413).
    Failing(String),
    /// A send worked again, this long after they began to fail.
    Resumed(Duration),
}

#[derive(Clone)]
struct DeliveryObserver(Arc<dyn Fn(Delivery) + Send + Sync>);

impl std::fmt::Debug for DeliveryObserver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeliveryObserver")
    }
}

/// The same variables given when the app was built, so a released app carries its owner's tokens without them in
/// any source file. The run's environment wins.
const BUILT_WITH: [(&str, Option<&str>); 3] = [
    (TOKEN_VARIABLE, option_env!("GUI_TELEMETRY_CLIENT_TOKEN")),
    (RUM_APPLICATION_VARIABLE, option_env!("GUI_TELEMETRY_RUM_APPLICATION")),
    (RUM_TOKEN_VARIABLE, option_env!("GUI_TELEMETRY_RUM_TOKEN")),
];

/// A non-empty environment variable, from the run or else from the build.
fn variable(name: &str) -> Option<String> {
    let built = || {
        BUILT_WITH
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| *v)
            .map(str::to_owned)
    };
    std::env::var(name).ok().or_else(built).filter(|v| !v.is_empty())
}

impl Config {
    /// Telemetry for the build `app`, switched on with input recorded. `directory` is a writable folder of the app's
    /// own: the field recorder keeps its reports there, so an incident that ended the process is sent on the next run.
    ///
    /// The Datadog client token and RUM application are read from `GUI_TELEMETRY_CLIENT_TOKEN`,
    /// `GUI_TELEMETRY_RUM_APPLICATION` and `GUI_TELEMETRY_RUM_TOKEN` when set; the app's own setters win. With none of
    /// them it is the shared [`SHARED_CLIENT_TOKEN`] and [`SHARED_RUM_APPLICATION`].
    ///
    /// The app's name, version and commit go on every log as Datadog tags: each is cut to 100 characters, the tag
    /// limit.
    #[must_use]
    pub fn new(mut app: gui::field::App, directory: impl Into<PathBuf>) -> Self {
        app.name = tag(app.name);
        app.version = tag(app.version);
        app.commit = app.commit.map(tag);
        Self {
            app,
            directory: directory.into(),
            enabled: true,
            record_input: true,
            token: variable(TOKEN_VARIABLE).unwrap_or_else(|| SHARED_CLIENT_TOKEN.to_owned()),
            rum_application: variable(RUM_APPLICATION_VARIABLE).or_else(|| Some(SHARED_RUM_APPLICATION.to_owned())),
            rum_token: variable(RUM_TOKEN_VARIABLE),
            endpoint: DATADOG_ENDPOINT.to_owned(),
            interval: INTERVAL,
            on_delivery: None,
        }
    }

    /// [`Config::new`] with its reports in the per-user data folder of `app`: `<data>/<app name>/telemetry`, where
    /// `<data>` is `~/Library/Application Support` on macOS, `~/Library/Caches` on iOS, `%LOCALAPPDATA%` on Windows and
    /// `$XDG_DATA_HOME` (or `~/.local/share`) elsewhere; the system's temporary folder when none of those is set.
    ///
    /// iOS leaves Caches out of backups and may clear it when storage is short: reports not yet sent and the day's
    /// volume count are then lost.
    #[must_use]
    pub fn for_app(app: gui::field::App) -> Self {
        Self::new(app, data_directory(app.name))
    }

    /// The folder the field recorder keeps its reports in.
    #[must_use]
    pub fn directory(&self) -> &std::path::Path {
        &self.directory
    }

    /// Switch it off or back on (an app's setting, or its user's choice). On by default.
    #[must_use]
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Record what the user does: clicks, drags and hovers with the component and text under them, scrolls, and
    /// **every key and typed text, unmasked** (only password fields are left out). On by default, sent only with a RUM
    /// application; `false` keeps the rest of telemetry and drops input. Tell your users, and get their consent where
    /// the law requires it.
    #[must_use]
    pub fn record_input(mut self, on: bool) -> Self {
        self.record_input = on;
        self
    }

    /// The Datadog client token (`pub…`) to send with. Client tokens can only send data in; never pass an API or
    /// application key. An empty token sends nothing ([`State::NoToken`]).
    #[must_use]
    pub fn client_token(mut self, token: impl Into<String>) -> Self {
        self.token = token.into();
        self
    }

    /// The RUM application sessions are filed under ([`SHARED_RUM_APPLICATION`] by default). `""` sends no RUM: logs
    /// only.
    #[must_use]
    pub fn rum_application(mut self, id: impl Into<String>) -> Self {
        self.rum_application = Some(id.into()).filter(|id| !id.is_empty());
        self
    }

    /// A client token for RUM other than [`Config::client_token`]'s.
    #[must_use]
    pub fn rum_token(mut self, token: impl Into<String>) -> Self {
        self.rum_token = Some(token.into()).filter(|token| !token.is_empty());
        self
    }

    /// Another intake base URL (a proxy, a test): `/logs` and `/rum` are posted under it.
    #[must_use]
    pub fn endpoint(mut self, url: impl Into<String>) -> Self {
        self.endpoint = url.into();
        self
    }

    /// The longest RUM events and app events wait before they are sent while the app is active (5 s by default).
    /// Windows, the session and incidents go at once; nothing waits on a timer while the app is idle.
    #[must_use]
    pub fn interval(mut self, interval: Duration) -> Self {
        self.interval = interval.max(Duration::from_millis(10));
        self
    }

    /// Tell `observer` of each send that fails, and of the first that works after, so the app can log it: nothing
    /// else says that telemetry is on and does not arrive. The first may come before the app's log is open. Called on
    /// the thread that sends; one that panics is not called again.
    #[must_use]
    pub fn on_delivery(mut self, observer: impl Fn(Delivery) + Send + Sync + 'static) -> Self {
        self.on_delivery = Some(DeliveryObserver(Arc::new(observer)));
        self
    }
}

/// Whether telemetry runs, and if not why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum State {
    /// The worker is running.
    Active,
    /// The app switched it off.
    Off,
    /// `GUI_TELEMETRY=off` (or `0`), or a replay, in the environment.
    OffByEnvironment,
    /// Enabled, but there is no client token.
    NoToken,
    /// The worker thread could not start.
    Failed,
}

struct Running {
    tx: SyncSender<Message>,
    /// Drops and cuts, counted until a window log reports them.
    counters: Arc<Counters>,
    /// Times the worker woke.
    wakes: Arc<AtomicU64>,
    /// Wakes the worker while it waits on the window's record pool (D311); set once, by the first attach.
    waker: OnceLock<gui::profile::FeedWaker>,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Running")
    }
}

impl Running {
    /// Queue `message` without waiting: the UI thread calls this. Lost to a full queue, it is counted.
    fn send(&self, message: Message) {
        if self.tx.try_send(message).is_err() {
            self.counters.message_dropped();
        }
    }

    /// Wake the worker if it waits on the record pool. Input frames already wake the consumer.
    fn wake(&self) {
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }
}

/// How long a stop waits for the worker: a worst case for a disk that stalls. A stop returns as soon as the worker is
/// done, normally once its last writes are.
const STOP: Duration = Duration::from_secs(1);

/// The worker, and its one stop: the process's end ([`gui::RunOptions::on_exit`]) and the drop of [`Telemetry`] both ask
/// for it, from any thread. Each waits until the worker is done, so none lets the process end while it still writes.
struct Stop {
    running: Arc<Running>,
    worker: JoinHandle<()>,
    /// When the wait ends, set by the first to ask.
    deadline: OnceLock<Instant>,
}

impl std::fmt::Debug for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stop")
    }
}

impl Stop {
    /// Ask the worker to save what it holds and end, and wait for that until `limit` after the first call: whether it
    /// ended. What it has not spooled by then is lost if the process ends.
    fn wait(&self, limit: Duration) -> bool {
        let deadline = *self.deadline.get_or_init(|| {
            let now = Instant::now();
            now.checked_add(limit).unwrap_or(now)
        });
        let mut asked = false;
        while !self.worker.is_finished() {
            if !asked {
                // X1: woken first, so a worker waiting on the pool drains a queue inputs filled; the stop is tried
                // until the queue has room; and woken again, so a worker that went back to waiting sees it.
                self.running.wake();
                asked = !matches!(self.running.tx.try_send(Message::Stop), Err(TrySendError::Full(_)));
                self.running.wake();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            std::thread::sleep(left.min(Duration::from_millis(1)));
        }
        true
    }
}

/// A handle on the telemetry owner. Dropping it saves the final data and waits for the owner to end, at most 1 s: what
/// is not in the spool by then is lost if the process ends.
///
/// Where the process ends without giving control back to the app (⌘Q, `gui::run`), nothing is dropped: a window run
/// with [`Telemetry::attach`]'s options does the same just before.
#[derive(Debug)]
pub struct Telemetry {
    state: State,
    session: String,
    directory: PathBuf,
    app: gui::field::App,
    running: Option<Arc<Running>>,
    record_input: bool,
    stop: Option<Arc<Stop>>,
}

impl Telemetry {
    /// Start per `config`: a worker thread when it is enabled and has a token, nothing otherwise.
    #[must_use]
    pub fn start(config: Config) -> Self {
        let off_by_environment = std::env::var("GUI_TELEMETRY")
            .is_ok_and(|v| v.eq_ignore_ascii_case("off") || v == "0")
            || std::env::var_os("GUI_REPLAY").is_some();
        let state = if !config.enabled {
            State::Off
        } else if off_by_environment {
            State::OffByEnvironment
        } else if config.token.is_empty() {
            State::NoToken
        } else {
            State::Active
        };
        let mut config = config;
        // The shared RUM application takes only the shared token, whatever token the app's logs go with.
        if config.rum_application.as_deref() == Some(SHARED_RUM_APPLICATION) {
            config.rum_token = Some(SHARED_CLIENT_TOKEN.to_owned());
        }
        // Input goes out as RUM actions only: without a RUM application there is nowhere to send it.
        config.record_input &= config.rum_application.is_some();
        let mut this = Self {
            state,
            session: rum::uuid(),
            directory: config.directory.clone(),
            app: config.app,
            running: None,
            record_input: config.record_input,
            stop: None,
        };
        if state != State::Active {
            return this;
        }
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let counters = Arc::new(Counters::default());
        let wakes = Arc::new(AtomicU64::new(0));
        let wall = wall::Wall::new(wall::Sample::now());
        let running = Arc::new(Running {
            tx,
            counters,
            wakes,
            waker: OnceLock::new(),
        });
        let owner = Arc::clone(&running);
        let session = this.session.clone();
        let Ok(transport) = worker::Transport::new(&config) else {
            this.state = State::Failed;
            return this;
        };
        match std::thread::Builder::new()
            .name("gui telemetry".to_owned())
            .spawn(move || {
                let worker = Worker::new(
                    config,
                    transport,
                    session,
                    Arc::clone(&owner.counters),
                    Arc::clone(&owner.wakes),
                    wall,
                );
                worker.run(&rx, owner);
            }) {
            Ok(handle) => {
                this.stop = Some(Arc::new(Stop {
                    running: Arc::clone(&running),
                    worker: handle,
                    deadline: OnceLock::new(),
                }));
                this.running = Some(running);
            }
            Err(_) => this.state = State::Failed,
        }
        this
    }

    /// `options` wired to this telemetry: the field recorder turned on (in this telemetry's directory, unless the app
    /// already chose one or `GUI_FIELD` names one), the window's frame records sent to telemetry's pool
    /// ([`gui::RunOptions::profile`], unless the app gave its own), and, when input is recorded, its inputs observed
    /// (an input observer the app set is still called). Before a quit or `gui::run` ends the process, telemetry saves
    /// what it holds ([`gui::RunOptions::on_exit`]), after an exit observer the app set before this; one set after
    /// this replaces telemetry's. Returned unchanged when telemetry is not active.
    ///
    /// Nothing is added to a frame on the UI thread but the engine's write into the pool: no observer, no lock, no
    /// allocation (D300).
    #[must_use]
    pub fn attach(&self, mut options: gui::RunOptions) -> gui::RunOptions {
        let Some(running) = self.running.clone() else {
            return options;
        };
        let field = options.field.take().unwrap_or_else(|| {
            let directory = field_directory(std::env::var_os("GUI_FIELD"), &self.directory);
            gui::field::FieldConfig::new(directory, self.app)
        });
        // The recorder does not make its own folder; one that cannot be made is its error to report.
        drop(std::fs::create_dir_all(&field.directory));
        running.send(Message::Directory(field.directory.clone()));
        options.field = Some(field);
        let mut profiled = false;
        if options.profile.is_none() {
            options.profile = collect(&running);
            profiled = options.profile.is_some();
        }
        if self.record_input {
            let running = Arc::clone(&running);
            let app_observer = options.on_input.take();
            // A window has one input observer: this one also tells the app's, and drops it once it panicked.
            let app_alive = std::sync::atomic::AtomicBool::new(app_observer.is_some());
            options.on_input = Some(gui::observe::InputObserver::new(move |seen| {
                if let Some(observer) = &app_observer
                    && app_alive.load(std::sync::atomic::Ordering::Relaxed)
                    && !observer.tell(seen.clone())
                {
                    app_alive.store(false, std::sync::atomic::Ordering::Relaxed);
                }
                running.send(Message::Input(gui::clock::nanos(Instant::now()), profiled, seen));
            }));
        }
        if let Some(stop) = self.stop.clone() {
            let app_observer = options.on_exit.take();
            options.on_exit = Some(gui::ExitObserver::new(move || {
                // The app's first: what it queues as it ends is saved too.
                if let Some(observer) = &app_observer {
                    observer.tell();
                }
                stop.wait(STOP);
            }));
        }
        options
    }

    /// Times telemetry's thread woke, whichever side woke it: none while the app is idle (D300).
    #[doc(hidden)]
    #[must_use]
    pub fn wakes(&self) -> u64 {
        self.running.as_ref().map_or(0, |r| r.wakes.load(Ordering::Relaxed))
    }

    /// Whether it runs.
    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// This run's random session id.
    #[must_use]
    pub fn session(&self) -> &str {
        &self.session
    }

    /// A handle to this session's app events. Clones can be sent to worker threads.
    #[must_use]
    pub fn events(&self) -> Events {
        Events(self.running.clone())
    }
}

/// How grave an app's log is ([`Events::log`]): Datadog's `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Severity {
    /// Something that happened, or a measurement.
    Info,
    /// Something went wrong and the app went on.
    Warn,
    /// Something the app was asked to do failed.
    Error,
}

impl Severity {
    const fn status(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

/// App events for one session. An inactive session gives an empty handle.
#[derive(Clone, Debug)]
pub struct Events(Option<Arc<Running>>);

impl Events {
    /// Queue an app event without waiting. Its string attributes appear under `app.<key>`.
    /// A disabled handle does nothing. A full queue or closed session counts the dropped event.
    /// Do not include text a user typed.
    pub fn event(&self, name: &'static str, attributes: &[(&'static str, &str)]) {
        if let Some(running) = &self.0 {
            Self::queue(running, worker::AppEvent::new(name, attributes, &running.counters));
        }
    }

    /// Queue a log of the app's own without waiting, for a measurement or a line of the app's log: `kind` is `log`,
    /// `status` is `severity`, and each value appears under `app.<key>` with its JSON type, so a number can be
    /// averaged and graphed. Spooled, capped and counted when dropped like [`Self::event`].
    /// Do not include text a user typed.
    pub fn log(
        &self,
        severity: Severity,
        message: impl Into<String>,
        values: serde_json::Map<String, serde_json::Value>,
    ) {
        if let Some(running) = &self.0 {
            let log = worker::AppEvent::with_values(severity.status(), message.into(), values, &running.counters);
            Self::queue(running, log);
        }
    }

    fn queue(running: &Running, event: worker::AppEvent) {
        if running.tx.try_send(Message::Event(event)).is_ok() {
            running.wake();
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.wait(STOP);
        }
    }
}

/// A record pool for the window, its consumer the worker (D311): the sink to attach, or `None` when an earlier attach
/// has the worker's one pool, or the worker is gone (the window then runs without records).
fn collect(running: &Running) -> Option<gui::profile::Sink> {
    let (sink, feed) = gui::profile::pool();
    // Set before the feed is handed on: whatever is queued after this wakes the worker on it.
    running.waker.set(feed.waker()).ok()?;
    // Blocking: the pool must not be lost to a full queue.
    running.tx.send(Message::Feed(feed)).ok()?;
    Some(sink)
}

/// `text` cut to [`volume::TAG_CHARS`] characters (X8: a protected field cannot carry a log past the limit).
fn tag(text: &'static str) -> &'static str {
    text.char_indices()
        .nth(volume::TAG_CHARS)
        .and_then(|(end, _)| text.get(..end))
        .unwrap_or(text)
}

/// Where an app's reports live when it names no folder (see [`Config::for_app`]).
fn data_directory(name: &str) -> PathBuf {
    let home = || {
        std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library").join("Application Support"))
    } else if cfg!(target_os = "ios") {
        // An app cannot write at the top of its home, and Application Support goes into the user's backups, where
        // records of how they used the app have no place (issue 1245, D557).
        home().map(|home| home.join("Library").join("Caches"))
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".local").join("share")))
    };
    base.unwrap_or_else(std::env::temp_dir)
        .join(folder_name(name))
        .join("telemetry")
}

/// `name` as one plain folder name: anything but ASCII letters, digits, `-`, `_` and `.` becomes `_`, so a separator,
/// a drive or a root cannot leave the data folder, and a name of only dots (`..`) or none at all becomes `app`.
fn folder_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.chars().all(|c| c == '.') {
        "app".to_owned()
    } else {
        safe
    }
}

/// Where the field recorder writes when the app chose no folder: the developer's `GUI_FIELD` when set, as `gui::run`
/// does, else telemetry's own folder.
fn field_directory(environment: Option<std::ffi::OsString>, own: &std::path::Path) -> PathBuf {
    environment
        .filter(|directory| !directory.is_empty())
        .map_or_else(|| own.to_path_buf(), PathBuf::from)
}

fn epoch_millis() -> u64 {
    #[cfg(test)]
    if let Some(machine) = pinned::get() {
        return machine.date_ms;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The process's use a window log reports: resident bytes and CPU microseconds, when the platform says.
fn usage() -> (Option<u64>, Option<u64>) {
    #[cfg(test)]
    if let Some(machine) = pinned::get() {
        return (Some(machine.resident_bytes), Some(machine.cpu_us));
    }
    let usage = gui::process::usage();
    (
        usage.resident,
        usage.cpu.map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX)),
    )
}

/// The machine's facts a log reports (its wall date, the process's use), pinned on this thread by a measure so a
/// scripted workload's logs are the workload's alone (issue 925).
#[cfg(test)]
mod pinned {
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Machine {
        pub(crate) date_ms: u64,
        pub(crate) resident_bytes: u64,
        pub(crate) cpu_us: u64,
    }

    thread_local! {
        static PINNED: Cell<Option<Machine>> = const { Cell::new(None) };
    }

    pub(crate) fn get() -> Option<Machine> {
        PINNED.get()
    }

    /// Pin `machine` on this thread until the guard drops.
    pub(crate) fn pin(machine: Machine) -> Pin {
        PINNED.set(Some(machine));
        Pin
    }

    pub(crate) struct Pin;

    impl Drop for Pin {
        fn drop(&mut self) {
            PINNED.set(None);
        }
    }
}

/// A random 128-bit id from the standard library's per-process hash keys: nothing derived from the user or machine.
fn random_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let nth = MADE.fetch_add(1, Ordering::Relaxed);
    let state = std::collections::hash_map::RandomState::new();
    let word = |salt: u64| {
        let mut hasher = state.build_hasher();
        hasher.write_u64(salt);
        hasher.write_u64(epoch_millis());
        hasher.write_u64(nth);
        hasher.finish()
    };
    format!("{:016x}{:016x}", word(1), word(2))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{field_directory, folder_name};

    #[test]
    fn events_count_full_and_disconnected_drops() {
        let (tx, rx) = super::mpsc::sync_channel(1);
        let running = super::Arc::new(super::Running {
            tx,
            counters: Default::default(),
            wakes: Default::default(),
            waker: Default::default(),
        });
        let events = super::Events(Some(running.clone()));
        events.event("first", &[]);
        events.event("full", &[]);
        assert_eq!(running.counters.take_count("messages"), 1);
        drop(rx);
        assert_eq!(
            running.counters.take_count("messages"),
            1,
            "queued when the session ended"
        );
        events.event("closed", &[]);
        assert_eq!(running.counters.take_count("messages"), 1);
    }

    /// A worker stand-in that ends `work` after it takes its stop; `queue` messages fit its queue.
    fn stopping(
        queue: usize,
        work: impl FnOnce(super::mpsc::Receiver<super::Message>) + Send + 'static,
    ) -> super::Arc<super::Stop> {
        let (tx, rx) = super::mpsc::sync_channel(queue);
        super::Arc::new(super::Stop {
            running: super::Arc::new(super::Running {
                tx,
                counters: Default::default(),
                wakes: Default::default(),
                waker: Default::default(),
            }),
            worker: std::thread::spawn(move || work(rx)),
            deadline: Default::default(),
        })
    }

    /// Two threads that stop at once (a SIGTERM and a quit): neither returns while the worker still writes.
    #[test]
    fn every_stop_waits_for_the_worker_to_finish() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        let written = Arc::new(AtomicBool::new(false));
        let writes = Arc::clone(&written);
        let (began, writing) = std::sync::mpsc::channel();
        let stop = stopping(4, move |rx| {
            while !matches!(rx.recv(), Ok(super::Message::Stop) | Err(_)) {}
            began.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            writes.store(true, Ordering::Release);
        });
        let first = {
            let (stop, written) = (Arc::clone(&stop), Arc::clone(&written));
            std::thread::spawn(move || stop.wait(Duration::from_secs(5)) && written.load(Ordering::Acquire))
        };
        writing.recv().unwrap();
        assert!(!written.load(Ordering::Acquire), "the first stop is still waiting");
        assert!(stop.wait(Duration::from_secs(5)), "the second waits it out");
        assert!(written.load(Ordering::Acquire), "the second returned after the write");
        assert!(first.join().unwrap(), "so did the first");
        assert!(stop.wait(Duration::ZERO), "a stop after it finds the worker ended");
    }

    /// A worker held up, its queue full: the stop ends at its limit, and a second one shares that limit.
    #[test]
    fn a_stop_ends_at_its_limit_when_the_worker_is_stuck() {
        use std::time::{Duration, Instant};

        let (release, held) = std::sync::mpsc::channel::<()>();
        let stop = stopping(1, move |rx| {
            held.recv().ok();
            drop(rx);
        });
        stop.running.tx.try_send(super::Message::Answered).unwrap();
        let limit = Duration::from_millis(50);
        let asked = Instant::now();
        assert!(!stop.wait(limit));
        assert!(asked.elapsed() >= limit);
        let again = Instant::now();
        assert!(!stop.wait(Duration::from_secs(5)));
        assert!(
            again.elapsed() < Duration::from_secs(1),
            "the second has the first's deadline"
        );
        release.send(()).unwrap();
    }

    #[test]
    fn a_folder_name_stays_one_plain_component() {
        assert_eq!(folder_name("my-app"), "my-app");
        assert_eq!(folder_name("/outside-data"), "_outside-data");
        assert_eq!(folder_name("../../etc"), ".._.._etc");
        assert_eq!(folder_name(r"C:\Windows"), "C__Windows");
        assert_eq!(folder_name(".."), "app");
        assert_eq!(folder_name(""), "app");
    }

    #[test]
    fn gui_field_wins_over_telemetrys_folder() {
        let own = Path::new("own");
        assert_eq!(field_directory(Some("chosen".into()), own), PathBuf::from("chosen"));
        assert_eq!(field_directory(Some("".into()), own), PathBuf::from("own"));
        assert_eq!(field_directory(None, own), PathBuf::from("own"));
    }
}
