//! Telemetry for gui apps, sent to the Datadog whose client token it is given (none is built in).
//!
//! It is on by default (D281): an app that runs through `shadcn::run` sends without a line of its own, and one that
//! runs `gui::run` itself needs two; the README lists everything that is sent.
//!
//! ```no_run
//! # fn setup() -> impl FnOnce() -> gui::Element + Clone + 'static { || gui::IntoElement::into_element(gui::div()) }
//! use gui_telemetry::{Config, Telemetry};
//!
//! let telemetry = Telemetry::start(Config::for_app(gui::field::app!()));
//! let options = telemetry.attach(gui::RunOptions::default());
//! gui::run("My app", setup, options);
//! ```
//!
//! An app opts out with [`Config::enabled`]`(false)`; `GUI_TELEMETRY=off` switches it off whatever the app asks, and a
//! replay (`GUI_REPLAY`) never sends. Without a client token nothing is sent. When on, one worker thread (never the UI
//! thread) posts to Datadog's logs intake: the session and its environment, frame timings summed over windows, the
//! incidents the field recorder wrote (panics, hangs, faults, slow input, duplicate keys, aborts), and any
//! [`Telemetry::event`]. Given a RUM application ([`Config::rum_application`]) it also posts RUM events: one session
//! and view per run, slow frames as long tasks and incidents as errors, and what the user does, typed text included
//! ([`Config::record_input`], on by default).
//!
//! Nothing here panics, and a failed send is kept, bounded, for the next try.

mod incidents;
mod rum;
mod worker;

use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gui::inspect::FrameReport;
use serde_json::Value;

use crate::worker::{FrameSample, Message, Worker};

/// The environment variable a Datadog **client token** (`pub…`) is read from at run time, unless the app gives one
/// ([`Config::client_token`]). No token is built into the crate: without one nothing is sent.
const TOKEN_VARIABLE: &str = "GUI_TELEMETRY_CLIENT_TOKEN";
/// The environment variable the RUM application id is read from, unless the app gives one
/// ([`Config::rum_application`]). Without one no RUM event is sent.
const RUM_APPLICATION_VARIABLE: &str = "GUI_TELEMETRY_RUM_APPLICATION";
/// The environment variable a separate RUM client token is read from; the logs' token otherwise.
const RUM_TOKEN_VARIABLE: &str = "GUI_TELEMETRY_RUM_TOKEN";
/// Datadog US1 intake for client tokens.
const DATADOG_ENDPOINT: &str = "https://browser-intake-datadoghq.com/api/v2";
const INTERVAL: Duration = Duration::from_secs(30);
/// How often it sends while input is recorded: the end of a run loses at most this much.
const INPUT_INTERVAL: Duration = Duration::from_secs(5);
/// Most messages queued to the worker before new ones are dropped.
const QUEUE: usize = 4096;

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
    /// `GUI_TELEMETRY_RUM_APPLICATION` and `GUI_TELEMETRY_RUM_TOKEN` when set; the app's own setters win.
    #[must_use]
    pub fn new(app: gui::field::App, directory: impl Into<PathBuf>) -> Self {
        Self {
            app,
            directory: directory.into(),
            enabled: true,
            record_input: true,
            token: variable(TOKEN_VARIABLE).unwrap_or_default(),
            rum_application: variable(RUM_APPLICATION_VARIABLE),
            rum_token: variable(RUM_TOKEN_VARIABLE),
            endpoint: DATADOG_ENDPOINT.to_owned(),
            interval: INTERVAL,
        }
    }

    /// [`Config::new`] with its reports in the per-user data folder of `app`: `<data>/<app name>/telemetry`, where
    /// `<data>` is `~/Library/Application Support` on macOS, `%LOCALAPPDATA%` on Windows and `$XDG_DATA_HOME` (or
    /// `~/.local/share`) elsewhere; the system's temporary folder when none of those is set.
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
    /// application key. Without a token nothing is sent ([`State::NoToken`]).
    #[must_use]
    pub fn client_token(mut self, token: impl Into<String>) -> Self {
        self.token = token.into();
        self
    }

    /// The RUM application sessions are filed under. Without one, logs are sent and RUM is not.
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

    /// How often the worker sends.
    #[must_use]
    pub fn interval(mut self, interval: Duration) -> Self {
        self.interval = interval.max(Duration::from_millis(10));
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

#[derive(Debug)]
struct Running {
    tx: SyncSender<Message>,
    /// Messages lost to a full queue since the worker last looked.
    dropped: Arc<AtomicU64>,
}

impl Running {
    fn send(&self, message: Message) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(message) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// A handle on the telemetry worker. Dropping it sends what is left and ends the worker.
///
/// `gui::run` ends the process when the window closes, so nothing is dropped then: incidents are on disk and go out on
/// the next run, while the timings of the last, unfinished window are lost.
#[derive(Debug)]
pub struct Telemetry {
    state: State,
    session: String,
    directory: PathBuf,
    app: gui::field::App,
    running: Option<Arc<Running>>,
    record_input: bool,
    worker: Option<JoinHandle<()>>,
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
        // Input goes out as RUM actions only: without a RUM application there is nowhere to send it.
        config.record_input &= config.rum_application.is_some();
        let mut this = Self {
            state,
            session: rum::uuid(),
            directory: config.directory.clone(),
            app: config.app,
            running: None,
            record_input: config.record_input,
            worker: None,
        };
        if state != State::Active {
            return this;
        }
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let dropped = Arc::new(AtomicU64::new(0));
        let worker = Worker::new(config, this.session.clone(), Arc::clone(&dropped));
        match std::thread::Builder::new()
            .name("gui telemetry".to_owned())
            .spawn(move || worker.run(&rx))
        {
            Ok(handle) => {
                this.running = Some(Arc::new(Running { tx, dropped }));
                this.worker = Some(handle);
            }
            Err(_) => this.state = State::Failed,
        }
        this
    }

    /// `options` wired to this telemetry: the field recorder turned on (in this telemetry's directory, unless the app
    /// already chose one or `GUI_FIELD` names one) and each frame's timings observed. Returned unchanged when telemetry is not active. An
    /// observer the app set itself is still called.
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
                running.send(Message::Input(epoch_millis(), Box::new(seen)));
            }));
        }
        let app_observer = options.on_frame.take();
        // The window drops an observer that panicked; this wrapper does the same for the app's, which it holds.
        let app_alive = std::sync::atomic::AtomicBool::new(app_observer.is_some());
        options.on_frame = Some(gui::FrameObserver::new(move |report: &FrameReport| {
            if let Some(observer) = &app_observer
                && app_alive.load(std::sync::atomic::Ordering::Relaxed)
                && !observer.tell(report)
            {
                app_alive.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            running.send(Message::Frame(FrameSample::read(report)));
        }));
        options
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

    /// Record an app event with string attributes, sent under `app.<key>`. Nothing happens when telemetry is not
    /// active. Do not pass what a user typed.
    pub fn event(&self, name: &str, attributes: &[(&str, &str)]) {
        if let Some(running) = &self.running {
            let mut log = worker::base("event", name);
            for (key, value) in attributes {
                log.insert(format!("app.{key}"), Value::from(*value));
            }
            running.send(Message::Event(log));
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        if let Some(running) = self.running.take() {
            // Blocking: the stop must not be lost to a full queue.
            drop(running.tx.send(Message::Stop));
        }
        if let Some(worker) = self.worker.take() {
            drop(worker.join());
        }
    }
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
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
