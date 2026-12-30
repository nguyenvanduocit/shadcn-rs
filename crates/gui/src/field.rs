//! Opt-in, local field reports (ADR-0040).

use std::cell::RefCell;
use std::collections::BTreeMap;

pub(crate) mod replay;
pub(crate) use replay::run_replay;
pub use replay::{Replayed, Stuck, Trial, Unresolved, minimize, replay};
#[cfg(any(test, feature = "testing"))]
pub use replay::{Watch, replay_with_watch};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{
    AtomicBool, AtomicU8,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};
use web_time::{Duration, Instant};

use crate::compositor::input_log::{Event, FIELD_MAGIC, Header, Line, Observation, StampedEvent, Told, header_text};
use crate::engine::Site;
use crate::inspect::{Change, FrameReport, Timings};
use crate::reactive::{OwnerId, Phase};

crate::engine::engine_local! {
    [Shared("the recorder is live diagnostics; only a live engine world can access it")]
    static LIVE: RefCell<Option<Live>> = RefCell::new(None);
}

/// The app build that owns a report. Use [`app!`] in the app crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct App {
    /// Application name included in recorded field reports.
    pub name: &'static str,
    /// Application version that produced the recording.
    pub version: &'static str,
    /// Source revision of the recorded build, when available.
    pub commit: Option<&'static str>,
}

impl App {
    /// Identify the application and its version in a field recording.
    #[must_use]
    pub const fn new(name: &'static str, version: &'static str) -> Self {
        Self {
            name,
            version,
            commit: None,
        }
    }

    gui_api!(
        /// Set [`name`](Self::name).
        name: &'static str => [const],
        /// Set [`version`](Self::version).
        version: &'static str => [const],
        /// Set [`commit`](Self::commit).
        commit: Option<&'static str> => [const],
    );
}

/// Take the build identity from the calling app's crate.
#[macro_export]
#[doc(hidden)]
macro_rules! __gui_field_app {
    () => {
        $crate::field::App::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")).commit(option_env!("APP_COMMIT"))
    };
}

pub use crate::__gui_field_app as app;

/// Store reports in a local directory. User content is redacted by default.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldConfig {
    /// Directory for local recordings.
    pub directory: PathBuf,
    /// Build identity recorded with each session.
    pub app: App,
    /// Whether the local recording includes unredacted user content.
    pub full_content: bool,
}

impl FieldConfig {
    gui_api!(
        /// Set [`directory`](Self::directory).
        directory: PathBuf => [],
        /// Set [`app`](Self::app).
        app: App => [],
        /// Set [`full_content`](Self::full_content).
        full_content: bool => [const],
    );
}

impl FieldConfig {
    /// Configure recording in the supplied directory, tagged with the build's identity.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>, app: App) -> Self {
        Self {
            directory: directory.into(),
            app,
            full_content: false,
        }
    }

    /// Include unredacted user content in local reports.
    #[must_use]
    pub fn with_full_content(mut self) -> Self {
        self.full_content = true;
        self
    }

    pub(crate) fn configured(config: Option<Self>) -> Option<Self> {
        config.or_else(|| {
            std::env::var_os("GUI_FIELD").filter(|dir| !dir.is_empty()).map(|dir| {
                Self::new(
                    dir,
                    App {
                        name: "-",
                        version: "-",
                        commit: None,
                    },
                )
            })
        })
    }
}

const QUEUE: usize = 2048;
const FLUSH: Duration = Duration::from_millis(250);
const CAP: usize = 32_000_000;
const ENV_PENDING: &str = "# env pending       \n";
const BACKGROUND: &str = "background\n";
const FOREGROUND: &str = "foreground\n";
const INCIDENT_RESERVE: usize = 64_000;
const TRAILER_RESERVE: usize = 128;
const KEEP: usize = 32;
const PER_SIGNATURE: usize = 2;

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

fn hash(mut state: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        state = (state ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    state
}

fn epoch_nanos(time: std::time::SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()
}

fn identity_word(s: &str) -> String {
    crate::compositor::input_log::quote(&s.chars().take(256).collect::<String>())
}

pub(crate) fn signature_path(path: &str) -> String {
    scrubbed_segments(path).collect::<Vec<_>>().join("/")
}

/// The segments of `path` with no machine prefix, as a signature and a
/// site's code read it (D395: one scrub, so the two cannot drift): from
/// a registry crate's `<name>-<version>` on, else from `crates`, `library`
/// or the last `src`, `tests` or `examples`; an absolute path with none of
/// them keeps its file name. Allocates nothing.
pub(crate) fn scrubbed_segments(path: &str) -> impl Iterator<Item = &str> + Clone {
    let parts = move || path.split(['/', '\\']);
    let registry = parts()
        .zip(parts().skip(1))
        .position(|pair| pair == ("registry", "src"));
    let start = registry
        .map(|index| index.saturating_add(3))
        .or_else(|| parts().position(|p| p == "crates"))
        .or_else(|| parts().position(|p| p == "library"))
        .or_else(|| {
            parts()
                .enumerate()
                .filter(|(_, p)| matches!(*p, "src" | "tests" | "examples"))
                .last()
                .map(|(i, _)| i)
        })
        .unwrap_or_else(|| {
            if Path::new(path).is_absolute() {
                parts().count().saturating_sub(1)
            } else {
                0
            }
        });
    parts().skip(start)
}

fn environment() -> u64 {
    let mut context = parley::FontContext::new();
    let ids: Vec<_> = context.collection.family_ids().collect();
    let mut faces = Vec::new();
    for id in ids {
        let Some(family) = context.collection.family(id) else {
            continue;
        };
        let family_hash = hash(hash(FNV, family.name().as_bytes()), b"\0");
        for font in family.fonts() {
            let mut face = hash(family_hash, &font.index().to_le_bytes());
            // Hash the SFNT directory's checksums, so needing the data
            // of a font does not mean reading every glyph from disk.
            if let Some(blob) = font.load(Some(&mut context.source_cache))
                && let Ok(sfnt) = skrifa::FontRef::from_index(blob.as_ref(), font.index())
            {
                for table in sfnt.table_directory().table_records() {
                    face = hash(hash(face, &table.tag().to_be_bytes()), &table.checksum().to_le_bytes());
                }
            }
            faces.push(face);
        }
    }
    faces.sort_unstable();
    let fonts = faces.into_iter().fold(FNV, |h, face| hash(h, &face.to_le_bytes()));
    ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().fold(fonts, |h, var| {
        let value = std::env::var_os(var);
        let bytes = value.as_ref().map_or(b"".as_slice(), |v| v.as_encoded_bytes());
        hash(hash(h, bytes), b"\0")
    })
}

type Message = (Instant, Line);

#[derive(Default)]
struct IncidentJournal {
    counts: BTreeMap<u64, u64>,
    pending: std::collections::VecDeque<Message>,
}

#[derive(Default)]
struct SessionState {
    lossy: AtomicBool,
    closing: AtomicU8,
    pending: AtomicBool,
    thread_failed: AtomicBool,
    journal: Mutex<IncidentJournal>,
    background: Mutex<Background>,
    background_written: Condvar,
}

/// Whether the app is in the background, as the platform last said.
#[derive(Clone, Copy, Default)]
struct Background {
    now: bool,
    /// How many times the platform said so, and how many of these are in the file with all that was queued then.
    told: u64,
    written: u64,
}

#[derive(Clone)]
pub(crate) struct Sender {
    tx: SyncSender<Message>,
    state: Arc<SessionState>,
    wall: SystemTime,
}

impl Sender {
    pub(crate) fn track_thread_exit(&self) -> ThreadExit {
        ThreadExit(Arc::clone(&self.state))
    }

    pub(crate) fn send(&self, at: Instant, line: Line) {
        if self.state.closing.load(Acquire) != 0 {
            return;
        }
        if let Err(mpsc::TrySendError::Full(_)) = self.tx.try_send((at, line)) {
            self.state.lossy.store(true, Relaxed);
        }
    }

    fn incident(&self, at: Instant, incident: Incident, history: impl Iterator<Item = Summary>) {
        let mut journal = self.state.journal.lock().unwrap_or_else(PoisonError::into_inner);
        if self.state.closing.load(Acquire) != 0 {
            return;
        }
        let count = journal.counts.entry(incident.signature()).or_default();
        *count = count.saturating_add(1);
        if *count != 1 {
            return;
        }
        let batch = Line::IncidentBatch(Box::new((incident, history.collect())));
        if let Err(mpsc::TrySendError::Full(message)) = self.tx.try_send((at, batch)) {
            journal.pending.push_back(message);
            self.state.pending.store(true, Release);
            // The overflow record still survives, but its exact position
            // relative to the bounded input queue is no longer known.
            self.state.lossy.store(true, Relaxed);
        }
    }
}

pub(crate) struct ThreadExit(Arc<SessionState>);

impl Drop for ThreadExit {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.thread_failed.store(true, Release);
        }
    }
}

pub(crate) struct Session {
    pub(crate) sender: Sender,
    worker: JoinHandle<io::Result<()>>,
}

impl Session {
    pub(crate) fn start(config: FieldConfig, header: &Header) -> io::Result<Self> {
        let start = crate::clock::start();
        let wall = crate::clock::real_epoch();
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let state = Arc::new(SessionState::default());
        fs::create_dir_all(&config.directory)?;
        let (path, mut file) = new_session(&config.directory)?;
        if let Err(err) = write_header(&config, header, wall, &mut file) {
            quarantine(&path);
            return Err(err);
        }

        let worker_state = Arc::clone(&state);
        let worker = std::thread::Builder::new()
            .name("gui input log".to_owned())
            .spawn(move || {
                let result = write_records(&config, &file, &rx, start, &worker_state, CAP);
                if let Err(err) = &result {
                    quarantine(&path);
                    eprintln!("field recording {}: {err}", path.display());
                }
                drop(file);
                result?;
                let _directory = directory_lock(&config.directory)?;
                reconcile(&config.directory)
            })?;
        Ok(Self {
            sender: Sender { tx, state, wall },
            worker,
        })
    }

    /// The app entered the background, or left it: the report says so ([`Ended::Suspended`]). The writer thread
    /// writes the line at once, then the lines still queued. Entering waits for both, at most `limit`, as the process
    /// may be suspended right after.
    pub(crate) fn background(&self, entered: bool, limit: Duration) {
        let state = &self.sender.state;
        let mut background = state.background.lock().unwrap_or_else(PoisonError::into_inner);
        background.now = entered;
        background.told = background.told.saturating_add(1);
        // A full queue wakes the writer too: it looks here before each line.
        self.sender.tx.try_send((Instant::now(), Line::Wake)).ok();
        if entered && !self.worker.is_finished() {
            drop(
                state
                    .background_written
                    .wait_timeout_while(background, limit, |b| b.written < b.told),
            );
        }
    }

    /// Called by the platform after the producers have stopped. Only
    /// shutdown waits for the writer, so every queued line precedes the trailer.
    #[cfg(test)]
    pub(crate) fn finish(self) {
        self.request_finish(false);
        self.worker.join().ok();
    }

    fn request_finish(&self, cut: bool) {
        self.sender.state.closing.store(if cut { 2 } else { 1 }, Release);
        self.sender.tx.try_send((Instant::now(), Line::Wake)).ok();
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn worker_name(&self) -> Option<&str> {
        self.worker.thread().name()
    }

    pub(crate) fn finish_before(self, cut: bool, deadline: Instant) -> bool {
        self.request_finish(cut);
        wait_until(&self.worker, deadline);
        self.sender.state.thread_failed.load(Acquire)
    }
}

pub(crate) fn wait_until<T>(thread: &JoinHandle<T>, deadline: Instant) {
    while !thread.is_finished() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(1)));
    }
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

/// Keep a partial report from a known I/O error outside abort recovery.
fn quarantine(path: &Path) {
    fs::rename(path, path.with_extension("incomplete")).ok();
}

fn directory_lock(dir: &Path) -> io::Result<File> {
    let lock = open(&dir.join("field.lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn new_session(dir: &Path) -> io::Result<(PathBuf, File)> {
    let stamp = epoch_nanos(crate::clock::platform_wall());
    for nth in 0..u32::MAX {
        let stem = format!("gui-field-{stamp:020}-{}-{nth}", std::process::id());
        let path = dir.join(format!("{stem}.active"));
        let pending = path.with_extension("opening");
        match OpenOptions::new().write(true).create_new(true).open(&pending) {
            Ok(file) => {
                file.lock()?;
                if path.try_exists()?
                    || path.with_extension("log").try_exists()?
                    || path.with_extension("incomplete").try_exists()?
                {
                    drop(file);
                    fs::remove_file(&pending)?;
                    continue;
                }
                fs::rename(&pending, &path)?;
                return Ok((path, file));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("no free field session name"))
}

fn write_header(config: &FieldConfig, header: &Header, wall: SystemTime, file: &mut File) -> io::Result<()> {
    let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
    let mode = if config.full_content { "full" } else { "redacted" };
    let base = header_text(header, FIELD_MAGIC);
    let binary = std::env::args_os()
        .next()
        .and_then(|p| Path::new(&p).file_name().map(|s| s.to_string_lossy().into_owned()));
    let app = if config.app.name == "-" {
        binary.as_deref().unwrap_or("-")
    } else {
        config.app.name
    };
    let mut out = BufWriter::new(file);
    write!(
        out,
        "{base}build {} {} {}\ngui {} {}\nprofile {profile}\nseed {}\nwall {}\ncontent {mode}\n",
        identity_word(app),
        identity_word(config.app.version),
        identity_word(config.app.commit.unwrap_or("-")),
        env!("CARGO_PKG_VERSION"),
        identity_word(crate::COMMIT.unwrap_or("-")),
        crate::random::origin(),
        epoch_nanos(wall),
    )?;
    out.write_all(ENV_PENDING.as_bytes())?;
    out.flush()
}

#[cfg(test)]
fn write_session(
    config: &FieldConfig,
    file: File,
    rx: &Receiver<Message>,
    start: Instant,
    state: &SessionState,
    cap: usize,
) -> io::Result<()> {
    write_records(config, &file, rx, start, state, cap)?;
    drop(file);
    let _directory = directory_lock(&config.directory)?;
    reconcile(&config.directory)
}

fn finish_environment(out: &mut BufWriter<&File>, offset: u64, fingerprint: u64) -> io::Result<()> {
    // Replacing a fixed-width header slot leaves the body and cursor intact.
    let end = out.stream_position()?;
    out.seek(SeekFrom::Start(offset))?;
    writeln!(out, "env {fingerprint:016x}")?;
    out.seek(SeekFrom::Start(end))?;
    Ok(())
}

fn write_records(
    config: &FieldConfig,
    file: &File,
    rx: &Receiver<Message>,
    start: Instant,
    state: &SessionState,
    cap: usize,
) -> io::Result<()> {
    let header_end = file.metadata()?.len();
    let env_offset = header_end.saturating_sub(count(ENV_PENDING.len()));
    let dir = config.directory.clone();
    let (fingerprint, env) = mpsc::channel();
    std::thread::Builder::new()
        .name("gui field metadata".to_owned())
        .spawn(move || {
            fingerprint.send(environment()).ok();
            if let Ok(_directory) = directory_lock(&dir) {
                reconcile(&dir).ok();
            }
        })?;
    let mut bytes = usize::try_from(header_end).unwrap_or(usize::MAX);
    let mut out = BufWriter::with_capacity(64 * 1024, file);
    let mut truncated = false;
    let mut marked_lossy = false;
    let mut deadline: Option<Instant> = None;
    let mut priority = std::collections::VecDeque::new();
    let mut pending_env = true;
    // The last of the platform's words on the background that has its line.
    let mut lifecycle = 0;
    loop {
        if pending_env {
            match env.try_recv() {
                Ok(fingerprint) => {
                    finish_environment(&mut out, env_offset, fingerprint)?;
                    pending_env = false;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err(io::Error::other("field metadata worker stopped"));
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if state.lossy.load(Relaxed) && !marked_lossy {
            writeln!(out, "lossy")?;
            bytes = bytes.saturating_add(6);
            marked_lossy = true;
            out.flush()?;
        }
        let background = *state.background.lock().unwrap_or_else(PoisonError::into_inner);
        if background.told != lifecycle {
            lifecycle = background.told;
            let line = if background.now { BACKGROUND } else { FOREGROUND };
            out.write_all(line.as_bytes())?;
            bytes = bytes.saturating_add(line.len());
            out.flush()?;
        }
        if priority.is_empty() && state.pending.swap(false, Acquire) {
            let mut journal = state.journal.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::swap(&mut priority, &mut journal.pending);
        }
        let message = if let Some(message) = priority.pop_front() {
            message
        } else if state.closing.load(Acquire) != 0 {
            rx.try_recv().unwrap_or((Instant::now(), Line::Finish))
        } else if background.written != lifecycle {
            match rx.try_recv() {
                Ok(message) => message,
                // An incident that found the queue full.
                Err(mpsc::TryRecvError::Empty) if state.pending.load(Acquire) => continue,
                Err(mpsc::TryRecvError::Empty) => {
                    out.flush()?;
                    deadline = None;
                    state.background.lock().unwrap_or_else(PoisonError::into_inner).written = lifecycle;
                    state.background_written.notify_all();
                    continue;
                }
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        } else if let Some(at) = deadline {
            if Instant::now() >= at {
                out.flush()?;
                deadline = None;
                continue;
            }
            match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else if pending_env {
            match rx.recv_timeout(FLUSH) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else if let Ok(message) = rx.recv() {
            message
        } else {
            break;
        };
        let (at, line) = message;
        let line = match line {
            Line::IncidentBatch(batch) => {
                let (incident, history) = *batch;
                for report in history.into_iter().rev() {
                    priority.push_front((at, Line::Report(Box::new(report))));
                }
                Line::Incident(incident)
            }
            line => line,
        };
        if matches!(line, Line::Wake) {
            continue;
        }
        if matches!(line, Line::Finish) {
            let counts = {
                let mut journal = state.journal.lock().unwrap_or_else(PoisonError::into_inner);
                if !journal.pending.is_empty() {
                    std::mem::swap(&mut priority, &mut journal.pending);
                    continue;
                }
                // An incident producer that saw the session open may
                // have queued its batch while we waited for this lock.
                if let Ok(message) = rx.try_recv() {
                    priority.push_back(message);
                    continue;
                }
                std::mem::take(&mut journal.counts)
            };
            // A racing overflow before producers stopped may have happened
            // while this iteration waited for the finish message.
            if !marked_lossy && state.lossy.load(Relaxed) {
                writeln!(out, "lossy")?;
            }
            for (signature, count) in counts.into_iter().filter(|(_, count)| *count > 1) {
                let line = format!("0 incident-count {signature:016x} {}", count.saturating_sub(1));
                bytes = bytes.saturating_add(line.len().saturating_add(1));
                if bytes > cap.saturating_sub(TRAILER_RESERVE) {
                    writeln!(out, "lossy")?;
                    break;
                }
                writeln!(out, "{line}")?;
            }
            if state.closing.load(Acquire) == 2 {
                writeln!(out, "cut")?;
            }
            if pending_env {
                finish_environment(&mut out, env_offset, env.recv().map_err(io::Error::other)?)?;
            }
            writeln!(out, "end clean")?;
            return out.flush();
        }
        let incident = matches!(line, Line::Incident(_));
        let incident_detail = matches!(line, Line::Report(_));
        if truncated && !incident {
            continue;
        }
        let text = line.text(at, start, !config.full_content);
        let line_size = text.len().saturating_add(1);
        if !truncated && bytes.saturating_add(line_size) > cap.saturating_sub(INCIDENT_RESERVE) {
            truncated = true;
            writeln!(out, "truncated")?;
            bytes = bytes.saturating_add(10);
            out.flush()?;
            deadline = None;
            if !incident {
                continue;
            }
        }
        if bytes.saturating_add(line_size) > cap.saturating_sub(TRAILER_RESERVE) {
            state.lossy.store(true, Relaxed);
            continue;
        }
        writeln!(out, "{text}")?;
        bytes = bytes.saturating_add(line_size);
        if incident || incident_detail {
            out.flush()?;
            deadline = None;
        } else if deadline.is_none() {
            deadline = Instant::now().checked_add(FLUSH);
        }
    }
    out.flush()
}

#[derive(Default)]
struct Index {
    /// Signature, then cumulative (sessions, occurrences).
    counts: BTreeMap<String, (u64, u64)>,
    /// Sessions already counted, with their distinct signatures.
    sessions: BTreeMap<String, Vec<String>>,
}

impl Index {
    fn read(dir: &Path) -> io::Result<Self> {
        let path = dir.join("index.tsv");
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut index = Self::default();
        for line in BufReader::new(file).lines() {
            let line = line?;
            let mut fields = line.split('\t');
            match (fields.next(), fields.next()) {
                (Some("signature"), Some(sig)) => {
                    let number = |v: Option<&str>| v.and_then(|n| n.parse().ok()).unwrap_or_default();
                    index
                        .counts
                        .insert(sig.to_owned(), (number(fields.next()), number(fields.next())));
                }
                (Some("session"), Some(stem)) => {
                    index
                        .sessions
                        .insert(stem.to_owned(), fields.map(str::to_owned).collect());
                }
                _ => {}
            }
        }
        Ok(index)
    }

    fn write(&self, dir: &Path) -> io::Result<()> {
        let tmp = dir.join("index.pending");
        if let Err(e) = fs::remove_file(&tmp)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        let mut file = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(&tmp)?);
        writeln!(file, "# signature\thash\tsessions\toccurrences")?;
        for (sig, (sessions, hits)) in &self.counts {
            writeln!(file, "signature\t{sig}\t{sessions}\t{hits}")?;
        }
        for (stem, signatures) in &self.sessions {
            write!(file, "session\t{stem}")?;
            for sig in signatures {
                write!(file, "\t{sig}")?;
            }
            writeln!(file)?;
        }
        file.flush()?;
        file.get_ref().sync_all()?;
        fs::rename(tmp, dir.join("index.tsv"))
    }

    fn add(&mut self, stem: &str, hits: BTreeMap<String, u64>) {
        for (sig, hits) in &hits {
            let count = self.counts.entry(sig.clone()).or_default();
            count.0 = count.0.saturating_add(1);
            count.1 = count.1.saturating_add(*hits);
        }
        self.sessions.insert(stem.to_owned(), hits.into_keys().collect());
    }

    fn retained(&self) -> BTreeMap<&str, ()> {
        let mut signatures = BTreeMap::<&str, usize>::new();
        let mut keep = BTreeMap::new();
        for (stem, kinds) in self.sessions.iter().rev() {
            if keep.len() == KEEP {
                break;
            }
            if !kinds.is_empty()
                && kinds
                    .iter()
                    .all(|sig| signatures.get(sig.as_str()).copied().unwrap_or(0) >= PER_SIGNATURE)
            {
                continue;
            }
            for sig in kinds {
                let count = signatures.entry(sig).or_default();
                *count = count.saturating_add(1);
            }
            keep.insert(stem.as_str(), ());
        }
        keep
    }
}

/// How a report that no process writes any more ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    Clean,
    /// No clean end, and its last lifecycle line is `background`: it ended without a verdict, neither clean nor an
    /// abort, as iOS kills the apps it suspended without telling them.
    Suspended,
    Aborted,
}

fn inspect_session(file: &File) -> io::Result<(Ended, bool, BTreeMap<String, u64>, u64)> {
    let mut hits = BTreeMap::<String, u64>::new();
    let mut clean = false;
    let mut cut = false;
    let mut suspended = false;
    let mut frame = 0;
    let mut offset = 0_u64;
    let mut bytes = Vec::new();
    let mut reader = BufReader::new(file);
    loop {
        bytes.clear();
        let n = reader.read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        if bytes.last() != Some(&b'\n') {
            file.set_len(offset)?;
            break;
        }
        offset = offset.saturating_add(count(n));
        let Ok(line) = std::str::from_utf8(&bytes) else {
            continue;
        };
        clean = line == "end clean\n";
        cut |= line == "cut\n";
        suspended = line == BACKGROUND || (suspended && line != FOREGROUND);
        let mut words = line.split_whitespace();
        if !words
            .next()
            .is_some_and(|word| word.parse::<f64>().is_ok_and(|at| at.is_finite()))
        {
            continue;
        }
        match (words.next(), words.next(), words.next()) {
            (Some("incident"), Some(_), Some(sig)) if sig.len() == 16 && u64::from_str_radix(sig, 16).is_ok() => {
                let n = hits.entry(sig.to_owned()).or_default();
                *n = n.saturating_add(1);
            }
            (Some("incident-count"), Some(sig), Some(additional)) => {
                if let Some(n) = hits.get_mut(sig)
                    && let Ok(extra) = additional.parse::<u64>()
                {
                    *n = n.saturating_add(extra);
                }
            }
            (Some("obs"), Some("frame"), Some(n)) => frame = n.parse().unwrap_or(frame),
            _ => {}
        }
    }
    let ended = match (clean, suspended) {
        (true, _) => Ended::Clean,
        (false, true) => Ended::Suspended,
        (false, false) => Ended::Aborted,
    };
    Ok((ended, cut, hits, frame))
}

/// The directory lock serializes processes. A live writer holds its
/// session file lock, so another launch cannot mistake it for an abort.
fn reconcile(dir: &Path) -> io::Result<()> {
    let mut index = Index::read(dir)?;
    let mut ready = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if !stem.starts_with("gui-field-") || path.extension().is_none_or(|s| s != "active") {
            continue;
        }
        let mut file = match OpenOptions::new().read(true).append(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => continue,
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
        let (ended, cut, mut hits, frame) = inspect_session(&file)?;
        if ended == Ended::Aborted {
            let abort = Incident::new("abort", "session", "-", None, [None; 3], frame);
            let signature = format!("{:016x}", abort.signature());
            if let std::collections::btree_map::Entry::Vacant(hit) = hits.entry(signature) {
                // A crash can leave a partial last line.
                writeln!(file, "{}", abort.text(0.0))?;
                file.flush()?;
                hit.insert(1);
            }
        }
        if ended != Ended::Aborted && !cut && hits.is_empty() {
            drop(file);
            fs::remove_file(path)?;
            continue;
        }
        if !index.sessions.contains_key(stem) {
            index.add(stem, hits);
        }
        ready.push(path);
    }
    // Publish the counts before moving or pruning files. Should a process
    // die between those steps, the saved session IDs prevent recounting.
    if !ready.is_empty() {
        index.write(dir)?;
        for path in ready {
            fs::rename(&path, path.with_extension("log"))?;
        }
    }
    let keep = index.retained();
    let count = index.sessions.len();
    for stem in index.sessions.keys().filter(|s| !keep.contains_key(s.as_str())) {
        let path = dir.join(stem).with_extension("log");
        if let Err(e) = fs::remove_file(path)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
    }
    index
        .sessions
        .retain(|stem, _| dir.join(stem).with_extension("log").is_file());
    if index.sessions.len() != count {
        index.write(dir)?;
    }
    Ok(())
}

#[derive(Clone)]
pub(crate) struct Incident {
    kind: &'static str,
    site: &'static str,
    phase: &'static str,
    location: Option<(String, u32)>,
    components: Components,
    /// What the components are ([`Context::kinds`]); 0 when none is known.
    kinds: u64,
    frame: u64,
    duration: Option<Duration>,
}

impl Incident {
    fn new(
        kind: &'static str,
        site: &'static str,
        phase: &'static str,
        location: Option<(String, u32)>,
        components: Components,
        frame: u64,
    ) -> Self {
        Self {
            kind,
            site,
            phase,
            location: location.map(|(file, line)| (signature_path(&file), line)),
            components,
            kinds: 0,
            frame,
            duration: None,
        }
    }

    fn signature(&self) -> u64 {
        let file = self.location.as_ref().map_or("", |(path, _)| path.as_str());
        let words = [self.kind, self.site, self.phase, file];
        let mut state = words
            .into_iter()
            .chain(self.components.iter().flatten().copied())
            .fold(FNV, |h, word| hash(hash(h, word.as_bytes()), b"\0"));
        if self.kinds != 0 {
            // What they are, not only their names (issue 118).
            state = hash(state, &self.kinds.to_le_bytes());
        }
        self.duration.map_or(state, |took| {
            // Buckets are [50, 100), [100, 200), ... milliseconds.
            let bucket = took.as_millis().saturating_div(50).max(1).ilog2();
            hash(state, &bucket.to_le_bytes())
        })
    }

    pub(crate) fn text(&self, at: f64) -> String {
        let location = self.location.as_ref().map_or_else(
            || "-".to_owned(),
            |(path, line)| crate::compositor::input_log::quote(&format!("{path}:{line}")),
        );
        let mut line = format!(
            "{:.6} incident {} {:016x} frame {} site {} phase {} location {location}",
            at * 1000.0,
            self.kind,
            self.signature(),
            self.frame,
            self.site,
            self.phase,
        );
        if let Some(took) = self.duration {
            use std::fmt::Write as _;
            write!(line, " duration-ns {}", took.as_nanos()).ok();
        }
        for name in self.components.into_iter().flatten() {
            line.push(' ');
            line.push_str(&crate::compositor::input_log::quote(name));
        }
        line
    }
}

#[derive(Clone, Default)]
pub(crate) struct Summary {
    number: u64,
    counts: [u64; 14],
    timings: Timings,
    visits: crate::layout::Visits,
    paint: crate::inspect::PaintStats,
    footprint: crate::inspect::Footprint,
    drawn: crate::scene::Drawn,
    types: Vec<&'static str>,
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl Summary {
    fn read(&mut self, report: &FrameReport) {
        let mut added = 0_u64;
        let mut removed = 0_u64;
        let mut reordered = 0_u64;
        let mut moved = 0_u64;
        let mut resized = 0_u64;
        let mut repainted = 0_u64;
        for node in &report.diff.changes {
            let change = &node.change;
            match change {
                Change::Added { .. } => added = added.saturating_add(1),
                Change::Removed { .. } => removed = removed.saturating_add(1),
                Change::Reordered { .. } => reordered = reordered.saturating_add(1),
                Change::Updated { .. } => {
                    moved = moved.saturating_add(u64::from(change.moved()));
                    resized = resized.saturating_add(u64::from(change.resized()));
                    repainted = repainted.saturating_add(u64::from(change.repainted()));
                }
            }
        }
        self.number = report.number;
        self.counts = [
            count(report.setups.len()),
            report.layout.placements,
            report.layout.misses,
            report.layout.measures,
            count(report.diff.nodes),
            count(report.diff.changes.len()),
            added,
            removed,
            reordered,
            moved,
            resized,
            repainted,
            count(report.paint.recorded),
            report.bindings,
        ];
        self.timings = report.timings;
        self.visits = report.visits;
        self.paint = report.paint;
        self.footprint = report.footprint;
        self.drawn = report.drawn;
        self.types.clear();
        self.types.extend(report.setups.iter().copied());
    }

    fn digest(&self, access_nodes: usize) -> u64 {
        self.counts
            .into_iter()
            .chain([count(access_nodes)])
            .fold(FNV, |h, n| hash(h, &n.to_le_bytes()))
    }

    pub(crate) fn text(&self, at: f64) -> String {
        let t = self.timings;
        let v = self.visits;
        let p = self.paint;
        let f = self.footprint;
        let d = self.drawn;
        let mut line = format!(
            "{:.6} report frame {} timings-ns {} {} {} counts {:?} visits {} {} {} {} {} paint {} {} {} {} footprint {} {} {} drawn {} {} {} {} types",
            at * 1000.0,
            self.number,
            t.build.as_nanos(),
            t.layout.as_nanos(),
            t.paint.as_nanos(),
            self.counts,
            v.resolved,
            v.walked,
            v.repainted,
            v.placed,
            v.rebuilt,
            p.chunks,
            p.recorded,
            p.relaid,
            p.repainted,
            f.nodes,
            f.raster_bytes(),
            f.thread.map_or(0, |heap| heap.allocations),
            u8::from(d.submitted),
            d.encoded,
            d.uploaded,
            d.damage,
        );
        for name in &self.types {
            line.push(' ');
            line.push_str(&crate::compositor::input_log::quote(name));
        }
        line
    }
}

const HISTORY: usize = 9;
pub(crate) const HOP_BUDGET: Duration = Duration::from_millis(50);

struct Live {
    sender: Option<Sender>,
    drawn: u64,
    seen: Option<crate::compositor::Seen>,
    frames: [Summary; HISTORY],
    next: usize,
    pending: bool,
    access_nodes: usize,
    frame: u64,
    owners: crate::hash::Map<OwnerId, Owner>,
    context: Context,
    panicked: Vec<(PanicKey, Panic)>,
}

impl Live {
    fn incident(&self, incident: Incident) {
        let history = self
            .frames
            .iter()
            .cycle()
            .skip(self.next)
            .take(HISTORY)
            .filter(|r| r.number != 0)
            .cloned();
        if let Some(sender) = &self.sender {
            sender.incident(Instant::now(), incident, history);
        } else {
            replay::incident(&incident);
        }
    }

    fn finish_frame(&mut self, access_nodes: usize) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        let Some(report) = self.frames.get(self.next) else {
            return;
        };
        let t = report.timings;
        let digest = report.digest(access_nodes);
        if let Some(sender) = &self.sender {
            sender.send(
                Instant::now(),
                Line::Observed(Observation::Frame(report.number, digest)),
            );
        } else {
            replay::frame(report.number, digest, t.total());
        }
        self.next = self.next.saturating_add(1) % HISTORY;
        if t.total() > crate::devtools::HANG {
            let slowest = [("build", t.build), ("layout", t.layout), ("paint", t.paint)]
                .into_iter()
                .max_by_key(|&(_, took)| took)
                .map_or("build", |(phase, _)| phase);
            self.incident(Incident {
                duration: Some(t.total()),
                ..Incident::new("hang", "frame", slowest, None, [None; 3], self.frame)
            });
        }
    }
}

pub(crate) fn enter_ui(sender: Option<Sender>) {
    let Some(sender) = sender else { return };
    crate::clock::set_wall_epoch(sender.wall);
    enter(Some(sender));
}

fn enter(sender: Option<Sender>) {
    install_hook();
    LIVE.with_borrow_mut(|live| {
        *live = Some(Live {
            sender,
            drawn: 0,
            seen: None,
            frames: std::array::from_fn(|_| Summary::default()),
            next: 0,
            pending: false,
            access_nodes: 0,
            frame: 0,
            owners: crate::hash::Map::default(),
            context: Context::EMPTY,
            panicked: Vec::new(),
        })
    });
}

fn with_live<R>(f: impl FnOnce(&mut Live) -> R) -> Option<R> {
    LIVE.try_initialized(|live| {
        let mut state = live.try_borrow_mut().ok()?;
        let live = state.as_mut()?;
        crate::engine::field_world_is_live().then(|| f(live))
    })
    .flatten()
}

pub(crate) fn enabled() -> bool {
    LIVE.try_initialized(|live| live.try_borrow().is_ok_and(|live| live.is_some()))
        .unwrap_or(false)
        && crate::engine::field_world_is_live()
}

pub(crate) fn told(event: Told) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            sender.send(Instant::now(), Line::Event(Event::Told(event)));
        }
    });
}

pub(crate) fn record(at: Instant, line: Line) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            if let Line::Drawn(frame, _) = &line {
                live.drawn = *frame;
            }
            sender.send(at, line);
        }
    });
}

pub(crate) fn record_event(StampedEvent { at, seen, event }: StampedEvent) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            if live.seen != Some(seen) {
                let frame = match seen {
                    crate::compositor::Seen::BeforeFirst => None,
                    crate::compositor::Seen::Frame(frame) => Some(frame),
                };
                sender.send(at, Line::Observed(Observation::Seen(frame)));
                live.seen = Some(seen);
            }
            sender.send(at, Line::Event(event));
        }
    });
}

/// The UI can see the renderer's timeline before it consumes the queued draw
/// record. That record wakes the UI again, with the draw now ordered before
/// the hover turn that uses it.
pub(crate) fn hover_ready(seen: crate::compositor::Seen) -> bool {
    let crate::compositor::Seen::Frame(frame) = seen else {
        return true;
    };
    with_live(|live| live.sender.is_none() || frame <= live.drawn).unwrap_or(true)
}

pub(crate) fn turn(at: Instant) {
    record(at, Line::Observed(Observation::Turn));
}

pub(crate) fn stage_access_nodes(nodes: usize) {
    with_live(|live| live.access_nodes = nodes);
}

pub(crate) fn paste(text: Option<&str>) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            sender.send(
                Instant::now(),
                Line::Event(Event::Told(Told::Paste {
                    len: text.map(str::len),
                    text: text.map(str::to_owned),
                })),
            );
        }
    });
}

/// A clipboard image read ([`crate::clipboard::paste_image`]) as the field
/// log keeps it.
pub(crate) fn paste_image(image: Option<&crate::clipboard::Image>) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            let told = image.map(|i| crate::compositor::input_log::PastedImage {
                mime: i.mime.to_owned(),
                len: i.bytes.len(),
                bytes: Some(i.bytes.clone()),
            });
            sender.send(Instant::now(), Line::Event(Event::Told(Told::PasteImage(told))));
        }
    });
}

/// A clipboard files read ([`crate::clipboard::paste_files`]) as the field
/// log keeps it.
pub(crate) fn paste_files(files: Option<&[std::path::PathBuf]>) {
    with_live(|live| {
        if let Some(sender) = &live.sender {
            let told = Told::PasteFiles(files.map(<[std::path::PathBuf]>::to_vec));
            sender.send(Instant::now(), Line::Event(Event::Told(told)));
        }
    });
}

pub(crate) fn begin_frame() {
    with_live(|live| {
        live.frame = live.frame.saturating_add(1);
        if live.sender.is_none() {
            replay::start_frame(live.frame);
        }
        live.access_nodes = 0;
    });
}

pub(crate) fn stage_frame(report: &FrameReport) {
    with_live(|live| {
        if let Some(slot) = live.frames.get_mut(live.next) {
            slot.read(report);
            live.pending = true;
        }
    });
}

pub(crate) fn finish_frame(access_nodes: usize, report: Option<&FrameReport>) {
    with_live(|live| {
        live.finish_frame(access_nodes);
        if let Some(report) = report {
            for duplicate in &report.duplicate_keys {
                live.incident(Incident::new(
                    "duplicate-key",
                    duplicate.node,
                    "layout",
                    Some((duplicate.site.file().to_owned(), duplicate.site.line())),
                    [None; 3],
                    live.frame,
                ));
            }
        }
    });
}

pub(crate) fn fault(kind: &'static str, site: &'static str, phase: &'static str) {
    with_live(|live| live.incident(Incident::new(kind, site, phase, None, [None; 3], live.frame)));
}

/// A frame ran out of layout passes with work left over (D559). `reason`,
/// in the record's phase, says which kind; records from before the rule have
/// "layout" there and name whoever wrote.
pub(crate) fn layout_feedback(reason: &'static str, site: Option<&'static std::panic::Location<'static>>) {
    with_live(|live| {
        live.incident(Incident::new(
            "layout-feedback",
            site.map_or("scroller", |site| site.file()),
            reason,
            site.map(|site| (site.file().to_owned(), site.line())),
            [None; 3],
            live.frame,
        ));
    });
}

pub(crate) fn text_range_fault(kind: &'static str, site: &'static std::panic::Location<'static>) {
    with_live(|live| {
        live.incident(Incident::new(
            kind,
            "text-range",
            "layout",
            Some((site.file().to_owned(), site.line())),
            [None; 3],
            live.frame,
        ));
    });
}

pub(crate) fn row_role_fault(source: crate::access::RowFault) {
    with_live(|live| {
        live.incident(Incident::new(
            source.reason,
            source.list,
            "layout",
            Some((source.site.file().to_owned(), source.site.line())),
            [None; 3],
            live.frame,
        ))
    });
}

pub(crate) fn slow_input(took: Duration) {
    with_live(|live| {
        live.incident(Incident {
            duration: Some(took),
            ..Incident::new("slow-input", "input", "render-hop", None, [None; 3], live.frame)
        })
    });
}

type Components = [Option<&'static str>; 3];

/// An owning component as the recorder keeps it (issue 118, D393): `name`
/// is what an incident line shows (its label, else its type's short name);
/// `what` is what it is. Its kind is [`SiteName::kind`]'s judgement
/// (`profile::site::kind_of`), hashed the first time a context reads the
/// owner, never at mount, and kept.
///
/// [`SiteName::kind`]: crate::profile::SiteName::kind
#[derive(Debug)]
struct Owner {
    name: &'static str,
    what: What,
    /// 0 until a context reads it.
    kind: std::cell::Cell<u64>,
}

/// What an owner is: a component body's full type name, label and source
/// file (D395), or an engine owner's own name.
#[derive(Clone, Copy, Debug)]
enum What {
    Body {
        ty: &'static str,
        label: Option<&'static str>,
        file: &'static str,
    },
    Engine(&'static str),
}

impl Owner {
    fn new(name: &'static str, what: What) -> Self {
        Self {
            name,
            what,
            kind: std::cell::Cell::new(0),
        }
    }

    /// Its kind, hashed on the first read.
    fn kind(&self) -> u64 {
        let kept = self.kind.get();
        if kept != 0 {
            return kept;
        }
        let kind = match self.what {
            What::Body { ty, label, file } => crate::profile::site::kind_of(ty, label, file),
            What::Engine(name) => crate::profile::site::engine_kind(name),
        };
        self.kind.set(kind);
        kind
    }
}

#[derive(Clone, Copy)]
struct Context {
    site: Option<Site>,
    phase: Phase,
    components: Components,
    /// What `components` are: their owners' kinds, folded (0 for none). One
    /// word, not a type per slot, so a failure carried in a `Result` stays
    /// small.
    kinds: u64,
}

impl Context {
    const EMPTY: Self = Self {
        site: None,
        phase: Phase::Idle,
        components: [None; 3],
        kinds: 0,
    };
}

pub(crate) struct ContextGuard {
    previous: Context,
    panics: usize,
}

impl Drop for ContextGuard {
    fn drop(&mut self) {
        with_live(|live| {
            live.context = self.previous;
            if !std::thread::panicking() {
                // A successful callback may have caught a panic of its
                // own. It cannot describe a later callback's failure.
                live.panicked.truncate(self.panics);
            }
        });
    }
}

pub(crate) fn context(site: Site, owner: Option<OwnerId>, name: Option<&'static str>) -> Option<ContextGuard> {
    if !enabled() {
        return None;
    }
    let phase = crate::reactive::field_phase();
    let owner = owner.or_else(crate::reactive::field_owner);
    with_live(|live| {
        if let (Some(owner), Some(name)) = (owner, name) {
            // An owner [`name_owner`] named keeps its type while it goes by
            // that name; another name makes it an engine owner of that name.
            let kept = live.owners.get(&owner).is_some_and(|c| c.name == name);
            if !kept {
                live.owners.insert(owner, Owner::new(name, What::Engine(name)));
            }
        }
        let mut components = [None; 3];
        let mut kinds = 0;
        if let Some(owner) = owner {
            let mut slots = components.iter_mut();
            crate::reactive::field_owners(owner, |owner| {
                if let Some(o) = live.owners.get(&owner) {
                    let Some(slot) = slots.next() else { return false };
                    *slot = Some(o.name);
                    kinds = hash(if kinds == 0 { FNV } else { kinds }, &o.kind().to_le_bytes());
                }
                true
            });
        }
        if components.iter().all(Option::is_none) {
            components = live.context.components;
            kinds = live.context.kinds;
        }
        ContextGuard {
            previous: std::mem::replace(
                &mut live.context,
                Context {
                    site: Some(site),
                    phase,
                    components,
                    kinds,
                },
            ),
            panics: live.panicked.len(),
        }
    })
}

/// Name `owner`, a component's scope about to run its setup: `name` is what
/// an incident line shows, `key` what it is (its signature's kind; issue
/// 118). Nothing is hashed here.
pub(crate) fn name_owner(owner: OwnerId, name: &'static str, key: crate::profile::site::Key) {
    let what = What::of(key);
    with_live(|live| live.owners.insert(owner, Owner::new(name, what)));
}

impl What {
    /// What a site's key says an owner is.
    fn of(key: crate::profile::site::Key) -> Self {
        match key {
            crate::profile::site::Key::Body(body) => Self::Body {
                ty: body.ty,
                label: body.label,
                file: body.at.file(),
            },
            crate::profile::site::Key::Engine(name) => Self::Engine(name),
        }
    }
}

pub(crate) fn forget_owner(owner: OwnerId) {
    with_live(|live| live.owners.remove(&owner));
}

pub(crate) struct Panic {
    context: Context,
    location: Option<(String, u32)>,
}

#[derive(PartialEq, Eq)]
struct PanicKey(std::any::TypeId, Option<u64>);

impl PanicKey {
    fn of(payload: &(dyn std::any::Any + Send)) -> Self {
        let text = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
        Self(payload.type_id(), text.map(|s| hash(FNV, s.as_bytes())))
    }
}

fn install_hook() {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            with_live(|live| {
                if live.panicked.len() >= 32 {
                    return;
                }
                live.panicked.push((
                    PanicKey::of(info.payload()),
                    Panic {
                        context: live.context,
                        location: info.location().map(|l| (l.file().to_owned(), l.line())),
                    },
                ));
            });
            previous(info);
        }));
    });
}

pub(crate) fn take_panic(payload: &(dyn std::any::Any + Send)) -> Option<Panic> {
    with_live(|live| {
        let key = PanicKey::of(payload);
        if let Some((_, matched)) = live.panicked.drain(..).find(|(candidate, _)| *candidate == key) {
            return matched;
        }
        Panic {
            context: live.context,
            location: None,
        }
    })
}

pub(crate) fn clear_panic() {
    with_live(|live| live.panicked.clear());
}

pub(crate) fn restore_panic(payload: &(dyn std::any::Any + Send), panic: Panic) {
    with_live(|live| {
        if live.panicked.len() >= 32 {
            live.panicked.pop();
        }
        live.panicked.insert(0, (PanicKey::of(payload), panic));
    });
}

pub(crate) fn panic(panic: Panic) {
    with_live(|live| {
        live.finish_frame(live.access_nodes);
        let ctx = panic.context;
        let phase = match ctx.phase {
            Phase::Idle => "idle",
            Phase::Effect => "effect",
            Phase::Render => "render",
            Phase::Layout => "layout",
            Phase::Paint => "paint",
            Phase::Access => "access",
        };
        // Site names come from the engine enum and need no redaction.
        live.incident(Incident {
            kinds: ctx.kinds,
            ..Incident::new(
                "panic",
                ctx.site.map_or("turn", Site::field_name),
                phase,
                panic.location,
                ctx.components,
                live.frame,
            )
        });
    });
}

/// Exercise the UI recording path over steady reports with the calling
/// executable's counting allocator. The writer and its allocations are
/// on their own thread, as in a window.
#[doc(hidden)]
#[cfg(any(test, feature = "testing"))]
pub fn measure_steady_frames(
    config: Option<FieldConfig>,
    frames: usize,
) -> io::Result<(Option<crate::heap::ThreadHeap>, Option<String>)> {
    let header = Header {
        platform: crate::compositor::input_log::Platform::Other,
        size: (1, 1),
        scale: 1.0,
        source: String::new(),
    };
    let session = config.map(|config| Session::start(config, &header)).transpose()?;
    let writer = session
        .as_ref()
        .and_then(|session| session.worker.thread().name().map(str::to_owned));
    let measured = std::thread::Builder::new()
        .spawn(move || {
            if let Some(session) = &session {
                enter_ui(Some(session.sender.clone()));
            }
            let measured = crate::app::measure_live_frames(frames);
            (measured, session)
        })?
        .join()
        .map_err(|_| io::Error::other("field allocation probe panicked"))?;
    if let Some(session) = measured.1 {
        session.finish_before(
            false,
            Instant::now()
                .checked_add(Duration::from_secs(5))
                .unwrap_or_else(Instant::now),
        );
    }
    Ok((measured.0, writer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::input_log::{InputLog, Platform};

    fn fixture(name: &str) -> (FieldConfig, Header) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("field-{name}-{}", std::process::id()));
        let header = Header {
            platform: Platform::Other,
            size: (80, 60),
            scale: 1.0,
            source: String::new(),
        };
        (FieldConfig::new(dir, app!()), header)
    }

    #[test]
    fn text_range_self_read_during_component_build_reports_the_query_site() {
        let (config, header) = fixture("text-range-self-read");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let reference = crate::TextRef::new();
        let site = std::cell::Cell::new(0_u32);
        let recorded_site = std::rc::Rc::new(site);
        let read_site = recorded_site.clone();
        let paragraph = crate::IntoElement::into_element(crate::text("self read").text_ref(&reference));
        let mut scenario = crate::Scenario::measuring(
            move || {
                read_site.set(line!().saturating_add(1));
                let measured = reference.rects(crate::TextRange::new(0..4));
                assert!(measured.is_empty());
                crate::div().child(paragraph)
            },
            80,
            60,
            1.0,
        )
        .expect("scenario");
        begin_frame();
        let report = scenario.frame("own text geometry").expect("frame");
        finish_frame(0, Some(&report));
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let site = format!("{}:{}", file!(), recorded_site.get());
        let reports = logs(&config.directory);
        assert!(
            reports.iter().any(|report| report
                .lines()
                .any(|line| { line.contains(" incident text-geometry-self-read ") && line.contains(&site) })),
            "fault at {site}: {reports:?}"
        );
        fs::remove_dir_all(config.directory).expect("remove fixture");
    }

    /// The record says which kind of work was left and where, so it is told
    /// from the ones of before D559 (phase "layout", no location).
    #[test]
    fn layout_feedback_is_recorded_with_its_reason_and_place() {
        let (config, header) = fixture("layout-feedback");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let site = std::panic::Location::caller();
        super::layout_feedback("late-size", Some(site));
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let reports = logs(&config.directory);
        let place = format!("{}:{}", site.file(), site.line());
        assert!(
            reports.iter().flat_map(|report| report.lines()).any(|line| {
                line.contains(" incident layout-feedback ")
                    && line.contains(" phase late-size ")
                    && line.contains(&place)
            }),
            "{place}: {reports:?}"
        );
        fs::remove_dir_all(config.directory).expect("remove fixture");
    }

    /// Class 1: an app's `ime_area` that panics answers nothing. The input
    /// method is still told of the node that types, by its whole box, and the
    /// fault names the site.
    #[test]
    fn class_1_an_ime_area_that_panics_leaves_the_whole_box() {
        use crate::{IntoElement, Styled};
        let (config, header) = fixture("ime-area-panic");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let focus = crate::FocusHandle::new();
        let mut scenario = crate::Scenario::measuring(
            move || {
                crate::div()
                    .child(
                        crate::div()
                            .size(40.0)
                            .track_focus(focus)
                            .on_ime(|_| {})
                            .ime_area(|_| panic!("an ime_area panicked")),
                    )
                    .into_element()
            },
            80,
            60,
            1.0,
        )
        .expect("scenario");
        scenario.settle().expect("frame");
        scenario.act("focus", || focus.focus());
        scenario.settle().expect("frame");
        // Asked inside a turn, so its answer is seen before the turn ends and
        // raises the panic.
        let told = std::cell::Cell::new(None);
        let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scenario.pipeline_mut().turn(|p| told.set(p.ime_target()));
        }));
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let reports = logs(&config.directory);
        fs::remove_dir_all(config.directory).expect("remove fixture");
        assert!(raised.is_err(), "the turn raises the panic as it ends");
        let told = told.get().expect("the input method is told of the node all the same");
        assert_eq!(told.field, focus.id());
        assert!(told.composes);
        assert_eq!((told.area.width, told.area.height), (40.0, 40.0), "its whole box");
        assert!(
            reports.iter().any(|r| r
                .lines()
                .any(|l| l.contains(" incident panic ") && l.contains(" site Ime "))),
            "{reports:?}"
        );
    }

    /// Class 1: an app's `drag_along` that panics names no axis. The finger
    /// drags the node whichever way it goes, as one without a `drag_along`,
    /// to its lift, and the fault names the site.
    #[test]
    fn class_1_a_drag_along_that_panics_leaves_the_drag() {
        use crate::{DragPhase, IntoElement, PointerKind, Styled, TouchEvent, TouchPhase};
        let (config, header) = fixture("drag-along-panic");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let page = crate::ScrollHandle::new();
        let phases: std::rc::Rc<RefCell<Vec<DragPhase>>> = std::rc::Rc::default();
        let told = std::rc::Rc::clone(&phases);
        let mut scenario = crate::Scenario::measuring(
            move || {
                let told = std::rc::Rc::clone(&told);
                crate::div()
                    .size(100.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .track_scroll(&page)
                    .child(
                        crate::div()
                            .height(400.0)
                            .drag_along(|| panic!("a drag_along panicked"))
                            .on_drag(move |e| told.borrow_mut().push(e.phase)),
                    )
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("scenario");
        scenario.settle().expect("frame");
        let mut finger = |phase, y| {
            let touch = TouchEvent::for_test(1, PointerKind::Touch, phase, 50.0, y);
            let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                scenario.send(crate::window::Input::Touch(touch));
            }))
            .is_err();
            scenario.settle().expect("frame");
            raised
        };
        // Up the page, which a node dragged sideways would leave to it.
        let raised = [
            finger(TouchPhase::Started, 90.0),
            finger(TouchPhase::Moved, 60.0),
            finger(TouchPhase::Moved, 50.0),
            finger(TouchPhase::Ended, 50.0),
        ];
        let offset = scenario.read(|| page.offset().1);
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let reports = logs(&config.directory);
        fs::remove_dir_all(config.directory).expect("remove fixture");
        assert_eq!(
            *phases.borrow(),
            [DragPhase::Start, DragPhase::Move, DragPhase::Move, DragPhase::End],
            "the finger drags it to its lift"
        );
        assert_eq!(offset, 0.0, "the page keeps still under the drag");
        assert_eq!(raised, [false, true, false, false], "asked once, as the pan began");
        assert!(
            reports.iter().any(|r| r
                .lines()
                .any(|l| l.contains(" incident panic ") && l.contains(" site Drag "))),
            "{reports:?}"
        );
    }

    #[test]
    fn session_start_does_not_wait_for_recovery_lock() {
        let (config, header) = fixture("startup-lock");
        fs::create_dir_all(&config.directory).expect("fixture");
        let locked = directory_lock(&config.directory).expect("lock");
        let (send, recv) = mpsc::channel();
        let dir = config.directory.clone();
        let starter = std::thread::spawn(move || {
            send.send(Session::start(config, &header)).expect("session result");
        });
        let started = recv.recv_timeout(Duration::from_secs(2));
        drop(locked);
        let session = started.expect("startup waited for recovery").expect("session");
        starter.join().expect("starter");
        session.finish();
        fs::remove_dir_all(dir).expect("remove fixture");
    }

    #[test]
    fn recorder_failure_is_not_an_abandoned_session() {
        let (config, header) = fixture("write-failure");
        fs::create_dir_all(&config.directory).expect("fixture");
        let (failed, mut file) = new_session(&config.directory).expect("writer failed");
        write_header(&config, &header, UNIX_EPOCH, &mut file).expect("header");
        quarantine(&failed);
        drop(file);
        let (abandoned, _) = new_session(&config.directory).expect("abandoned");
        let _lock = directory_lock(&config.directory).expect("lock");
        reconcile(&config.directory).expect("recovery");
        assert!(failed.with_extension("incomplete").is_file());
        assert!(!failed.with_extension("log").exists());
        assert!(
            fs::read_to_string(abandoned.with_extension("log"))
                .expect("report")
                .contains(" incident abort ")
        );
        drop(_lock);
        fs::remove_dir_all(config.directory).expect("remove fixture");
    }

    #[test]
    fn header_tokens_cannot_create_an_incident() {
        let (mut config, header) = fixture("header-incident");
        config.app.name = "incident";
        let session = Session::start(config.clone(), &header).expect("session");
        session.finish();
        assert!(logs(&config.directory).is_empty());
        fs::remove_dir_all(config.directory).expect("fixture");
    }

    #[test]
    fn a_report_with_a_rare_signature_survives_a_common_one() {
        let mut index = Index::default();
        index.add("1", BTreeMap::from([("panic".to_owned(), 1), ("hang".to_owned(), 1)]));
        for stem in ["2", "3"] {
            index.add(stem, BTreeMap::from([("hang".to_owned(), 1)]));
        }
        assert_eq!(index.retained().len(), 3);
    }

    #[test]
    fn panic_signature_ignores_machine_prefix() {
        let make = |path: &str| Incident::new("panic", "Click", "idle", Some((path.to_owned(), 1)), [None; 3], 1);
        assert_eq!(
            make("/home/a/work/crates/app/src/main.rs").signature(),
            make("/Users/b/repo/crates/app/src/main.rs").signature()
        );
    }

    #[test]
    fn dependency_crates_with_the_same_file_have_distinct_signatures() {
        let make = |path: &str| Incident::new("panic", "Click", "idle", Some((path.to_owned(), 1)), [None; 3], 1);
        let a = make("/home/a/.cargo/registry/src/index-a/alpha-1.2.0/src/lib.rs");
        let b = make("/home/a/.cargo/registry/src/index-a/beta-1.2.0/src/lib.rs");
        let same = make("/home/b/.cargo/registry/src/index-b/alpha-1.2.0/src/lib.rs");
        assert_ne!(a.signature(), b.signature());
        assert_eq!(a.signature(), same.signature());
    }

    /// Two component types of one short name, `card`, in two modules: each
    /// keeps the recorder's context its setup ran in.
    type Seen = std::rc::Rc<std::cell::Cell<Option<Context>>>;

    mod alpha {
        pub(super) fn card(seen: super::Seen) -> crate::ComponentElement {
            crate::once::component(move || {
                seen.set(super::super::with_live(|l| l.context));
                crate::text("alpha")
            })
        }
    }

    mod beta {
        pub(super) fn card(seen: super::Seen) -> crate::ComponentElement {
            crate::once::component(move || {
                seen.set(super::super::with_live(|l| l.context));
                crate::text("beta")
            })
        }
    }

    /// Class 8 (issue 118): an incident in one of two component types that
    /// share a short name (and a file, a site and a phase) has its own
    /// signature, labelled or not; its line still shows the short or given
    /// name.
    #[test]
    fn class8_two_component_types_of_one_short_name_sign_apart() {
        use crate::IntoElement;
        for labelled in [false, true] {
            enter(None);
            let (a, b): (Seen, Seen) = (Seen::default(), Seen::default());
            let (sa, sb) = (std::rc::Rc::clone(&a), std::rc::Rc::clone(&b));
            let mut scenario = crate::Scenario::measuring(
                move || {
                    let (x, y) = (alpha::card(sa), beta::card(sb));
                    let (x, y) = if labelled {
                        (x.named("Card"), y.named("Card"))
                    } else {
                        (x, y)
                    };
                    crate::div().child(x).child(y).into_element()
                },
                128,
                64,
                1.0,
            )
            .expect("scenario");
            scenario.frame("mount").expect("frame");
            LIVE.with_borrow_mut(Option::take);
            let sign = |c: Option<Context>| {
                let c = c.expect("its setup ran with the recorder live");
                Incident {
                    kinds: c.kinds,
                    ..Incident::new("panic", "Render", "build", None, c.components, 1)
                }
            };
            let (ia, ib) = (sign(a.get()), sign(b.get()));
            let shown = if labelled { "\"Card\"" } else { "\"card\"" };
            assert!(ia.text(0.0).contains(shown), "{}", ia.text(0.0));
            assert!(ib.text(0.0).contains(shown), "{}", ib.text(0.0));
            assert_ne!(ia.signature(), ib.signature(), "labelled {labelled}");
        }
    }

    /// A probe body: keeps the recorder's context its setup ran in. A
    /// macro, so each use is a closure type of its own.
    macro_rules! probe {
        ($seen:expr) => {{
            let seen: Seen = $seen;
            move || {
                seen.set(crate::field::with_live(|l| l.context));
                crate::text("probe")
            }
        }};
    }

    /// Bodies the recorder must sign apart or together (D392): two traits'
    /// method of one name, an impl per type argument, sibling closures.
    mod signed {
        use super::Seen;

        pub(super) struct Panel;

        pub(super) trait A {
            fn card(&self, seen: Seen) -> crate::ComponentElement;
        }

        pub(super) trait B {
            fn card(&self, seen: Seen) -> crate::ComponentElement;
        }

        impl A for Panel {
            fn card(&self, seen: Seen) -> crate::ComponentElement {
                crate::once::component(probe!(seen))
            }
        }

        impl B for Panel {
            fn card(&self, seen: Seen) -> crate::ComponentElement {
                crate::once::component(probe!(seen))
            }
        }

        pub(super) struct W<T>(std::marker::PhantomData<T>);

        impl W<u8> {
            pub(super) fn card(seen: Seen) -> crate::ComponentElement {
                crate::once::component(probe!(seen))
            }
        }

        impl W<u16> {
            pub(super) fn card(seen: Seen) -> crate::ComponentElement {
                crate::once::component(probe!(seen))
            }
        }

        /// Two components of one function.
        pub(super) fn siblings(seen: [Seen; 2]) -> [crate::ComponentElement; 2] {
            let [a, b] = seen;
            [crate::once::component(probe!(a)), crate::once::component(probe!(b))]
        }
    }

    /// The incidents two probes' setups would sign, mounted by `view`.
    fn two_incidents(view: fn([Seen; 2]) -> [crate::ComponentElement; 2]) -> [Incident; 2] {
        use crate::IntoElement;
        enter(None);
        let seen: [Seen; 2] = Default::default();
        let probes = seen.clone();
        let mut scenario = crate::Scenario::measuring(
            move || {
                let [x, y] = view(probes);
                crate::div().child(x).child(y).into_element()
            },
            128,
            64,
            1.0,
        )
        .expect("scenario");
        scenario.frame("mount").expect("frame");
        LIVE.with_borrow_mut(Option::take);
        seen.map(|s| {
            let c = s.get().expect("its setup ran with the recorder live");
            Incident {
                kinds: c.kinds,
                ..Incident::new("panic", "Render", "build", None, c.components, 1)
            }
        })
    }

    /// Class 8 (D392; review r1 findings 1 and 6): bodies of two traits'
    /// method of one name, and of an impl per type argument, sign apart
    /// though their lines show one name.
    #[test]
    fn class8_trait_and_per_argument_impls_sign_apart() {
        let [a, b] = two_incidents(|[x, y]| [signed::A::card(&signed::Panel, x), signed::B::card(&signed::Panel, y)]);
        assert_ne!(a.signature(), b.signature(), "two traits");
        let [a, b] = two_incidents(|[x, y]| [signed::W::<u8>::card(x), signed::W::<u16>::card(y)]);
        assert_ne!(a.signature(), b.signature(), "an impl per type argument");
        assert_eq!(a.text(0.0).contains("\"card\""), b.text(0.0).contains("\"card\""));
    }

    /// Class 8 (D392, issue 1030): a signature takes a body's kind (its
    /// type and label), so two unlabelled sibling closures sign together,
    /// as one line moved would, and apart once labelled.
    #[test]
    fn class8_sibling_closures_group_unless_labelled() {
        let [a, b] = two_incidents(signed::siblings);
        assert_eq!(a.signature(), b.signature(), "unlabelled siblings group");
        let [a, b] = two_incidents(|seen| {
            let [x, y] = signed::siblings(seen);
            [x.named("Left"), y.named("Right")]
        });
        assert_ne!(a.signature(), b.signature(), "labelled siblings part");
    }

    /// D393 (class 26): an owner's kind is the judgement its site's name
    /// makes, for a body, a labelled body and an engine site.
    #[test]
    fn an_owners_kind_is_its_site_names_kind() {
        use crate::profile::site::{Key, SiteName};
        let card = crate::once::component(|| crate::text("card"));
        let labelled = crate::once::component(|| crate::text("card")).named("Card");
        for key in [card.site, labelled.site, Key::Engine("app")] {
            let name = match key {
                Key::Body(body) => SiteName::body(&body, crate::profile::site::code_of(&body)),
                Key::Engine(name) => SiteName::engine(name),
            };
            let owner = Owner::new("shown", What::of(key));
            assert_eq!(owner.kind(), name.kind(), "{key:?}");
            assert_eq!(owner.kind(), name.kind(), "kept: {key:?}");
        }
    }

    #[test]
    fn frame_history_records_named_mounts_and_subsequent_binding_work() {
        use crate::IntoElement;
        let label = crate::Signal::new(String::from("first"));
        let mut scenario = crate::Scenario::measuring(
            move || {
                crate::once::component(move || crate::text_bound(move || label.get()))
                    .named("history-label")
                    .into_element()
            },
            128,
            64,
            1.0,
        )
        .expect("scenario");
        let mut history = Summary::default();
        history.read(&scenario.frame("mount").expect("frame"));
        assert!(history.types.contains(&"history-label"));
        assert_eq!(history.counts[0], count(history.types.len()));
        assert!(history.text(0.0).contains("history-label"));

        label.set(String::from("changed"));
        history.read(&scenario.frame("changed label").expect("frame"));
        assert!(history.types.is_empty());
        assert_eq!(history.counts[0], 0);
        assert!(history.counts[13] > 0);
        let digest = history.digest(0);
        history.counts[13] = 0;
        assert_ne!(history.digest(0), digest);
    }

    #[test]
    fn a_thousand_duplicate_reports_do_not_erase_a_panic() {
        let (config, header) = fixture("incidents-flood");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        for number in 1..=1000 {
            let report = FrameReport {
                number,
                duplicate_keys: vec![crate::component::DuplicateKey {
                    node: "each",
                    site: std::panic::Location::caller(),
                    key: "private key".to_owned(),
                    count: 2,
                }],
                ..FrameReport::default()
            };
            begin_frame();
            stage_frame(&report);
            finish_frame(0, Some(&report));
        }
        panic(Panic {
            context: Context::EMPTY,
            location: None,
        });
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let body = logs(&config.directory).pop().expect("report");
        assert_eq!(
            body.lines().filter(|l| l.contains(" incident duplicate-key ")).count(),
            1
        );
        assert_eq!(body.lines().filter(|l| l.contains(" incident panic ")).count(), 1);
        let index = Index::read(&config.directory).expect("index");
        assert!(index.counts.values().any(|&n| n == (1, 1000)));
        fs::remove_dir_all(config.directory).expect("fixture");
    }

    #[test]
    fn an_incident_survives_a_full_input_queue() {
        let (config, header) = fixture("incident-overflow");
        fs::create_dir_all(&config.directory).expect("fixture");
        let (_, mut file) = new_session(&config.directory).expect("session file");
        write_header(&config, &header, UNIX_EPOCH, &mut file).expect("header");
        let (tx, rx) = mpsc::sync_channel(1);
        let state = Arc::new(SessionState::default());
        let sender = Sender {
            tx,
            wall: UNIX_EPOCH,
            state: Arc::clone(&state),
        };
        let now = Instant::now();
        sender.send(now, Line::Event(Event::Moved(1.0, 2.0)));
        sender.incident(
            now,
            Incident::new("panic", "Click", "idle", None, [None; 3], 1),
            std::iter::empty(),
        );
        state.closing.store(1, Release);
        write_session(&config, file, &rx, now, &state, CAP).expect("write");
        let log = logs(&config.directory).pop().expect("report");
        assert!(log.contains(" incident panic ") && log.contains("lossy\n"));
        fs::remove_dir_all(config.directory).expect("fixture");
    }

    #[test]
    fn the_paste_boundary_and_dead_key_are_redacted_by_the_writer() {
        use winit::keyboard::Key;
        let (config, header) = fixture("paste");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let secret = "z秘密";
        paste(Some(secret));
        record(
            Instant::now(),
            Line::Event(Event::Key {
                key: Key::Dead(Some('β')),
                text: None,
                repeat: false,
            }),
        );
        fault("faulted", "check", "layout");
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let body = logs(&config.directory).pop().expect("report");
        assert!(!body.contains(secret) && !body.contains('β'));
        let parsed = InputLog::parse(&body).expect("log");
        assert!(matches!(
            parsed.events.as_slice(),
            [
                crate::compositor::input_log::Stamped {
                    event: Event::Told(Told::Paste {
                        len: Some(7),
                        text: None
                    }),
                    ..
                },
                crate::compositor::input_log::Stamped {
                    event: Event::Key {
                        key: Key::Dead(Some('a')),
                        ..
                    },
                    ..
                },
            ]
        ));
        fs::remove_dir_all(config.directory).expect("fixture");
    }

    #[test]
    fn paste_keeps_the_raw_input_until_the_writer() {
        let (tx, rx) = mpsc::sync_channel(1);
        enter_ui(Some(Sender {
            tx,
            state: Arc::new(SessionState::default()),
            wall: UNIX_EPOCH,
        }));
        paste(Some("raw content"));
        LIVE.with_borrow_mut(Option::take);
        let (_, line) = rx.try_recv().expect("queued paste");
        assert!(matches!(line, Line::Event(Event::Told(Told::Paste {
            len: Some(11), text: Some(text)
        })) if text == "raw content"));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_cold_world_does_not_record_into_the_live_session() {
        let (tx, rx) = mpsc::sync_channel(2);
        enter_ui(Some(Sender {
            tx,
            state: Arc::new(SessionState::default()),
            wall: UNIX_EPOCH,
        }));
        crate::testing::in_check(|| {
            assert!(!enabled());
            paste(Some("cold"));
            fault("faulted", "cold", "layout");
        });
        assert!(enabled());
        paste(Some("live"));
        let (_, line) = rx.try_recv().expect("live paste");
        assert!(matches!(line, Line::Event(Event::Told(Told::Paste { text: Some(text), .. })) if text == "live"));
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        LIVE.with_borrow_mut(Option::take);
    }

    #[test]
    fn a_panic_caught_by_a_successful_callback_does_not_tag_the_next_panic() {
        let (tx, _rx) = mpsc::sync_channel(1);
        enter_ui(Some(Sender {
            tx,
            state: Arc::new(SessionState::default()),
            wall: UNIX_EPOCH,
        }));
        {
            let _context = context(Site::Click, None, None).expect("callback context");
            restore_panic(
                &17_u64,
                Panic {
                    context: Context::EMPTY,
                    location: Some(("stale".to_owned(), 1)),
                },
            );
        }
        assert!(take_panic(&18_u64).expect("recording is active").location.is_none());
        LIVE.with_borrow_mut(Option::take);
    }

    #[test]
    fn a_panicking_frame_keeps_the_staged_access_node_count() {
        let (config, header) = fixture("panic-access");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        let report = FrameReport {
            number: 1,
            ..FrameReport::default()
        };
        begin_frame();
        stage_frame(&report);
        stage_access_nodes(7);
        panic(Panic {
            context: Context::EMPTY,
            location: None,
        });
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let body = logs(&config.directory).pop().expect("report");
        let expected = Summary::default().digest(7);
        let log = InputLog::parse(&body).expect("log");
        assert!(log.observed.iter().any(|o| o.what == Observation::Frame(1, expected)));
        fs::remove_dir_all(config.directory).expect("fixture");
    }

    fn logs(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .expect("directory")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|s| s == "log"))
            .map(|p| fs::read_to_string(p).expect("session"))
            .collect()
    }

    /// What the next open makes of a run that was killed after `live`: the writer stops with no trailer.
    fn killed_after(name: &str, live: impl FnOnce(&Session, &Path)) -> Vec<String> {
        let (config, header) = fixture(name);
        let session = Session::start(config.clone(), &header).expect("session");
        live(&session, &config.directory);
        let Session { sender, worker } = session;
        drop(sender);
        worker.join().expect("writer").expect("recovery");
        let reports = logs(&config.directory);
        fs::remove_dir_all(config.directory).expect("remove fixture");
        reports
    }

    const LIMIT: Duration = Duration::from_secs(5);

    /// What is in the file of the run under way: all a kill now would leave.
    fn live_report(dir: &Path) -> String {
        let active = fs::read_dir(dir)
            .expect("directory")
            .map(|e| e.expect("entry").path())
            .find(|p| p.extension().is_some_and(|s| s == "active"))
            .expect("the live report");
        fs::read_to_string(active).expect("report")
    }

    /// D555: iOS suspends the app as soon as it is told of the background, so the line is in the file by then.
    #[test]
    fn a_run_killed_in_the_background_is_no_abort() {
        let reports = killed_after("background-killed", |session, dir| {
            session.background(true, LIMIT);
            for i in 0..1000 {
                let text = live_report(dir);
                let last = text.lines().rfind(|l| matches!(*l, "background" | "foreground"));
                assert_eq!(last, Some("background"), "on return {i}");
                session.background(false, LIMIT);
                // Back again while the writer is anywhere in writing the line before.
                for _ in 0..i * 20 {
                    std::hint::spin_loop();
                }
                session.background(true, LIMIT);
            }
        });
        assert!(reports.is_empty(), "nothing to report: {reports:?}");
    }

    #[test]
    fn a_run_killed_after_it_came_back_is_an_abort() {
        let reports = killed_after("foreground-killed", |session, _| {
            session.background(true, LIMIT);
            session.background(false, LIMIT);
        });
        assert_eq!(reports.len(), 1);
        assert!(reports[0].contains(" incident abort "), "{reports:?}");
    }

    #[test]
    fn a_run_killed_in_the_background_keeps_its_hang() {
        let reports = killed_after("background-hang", |session, dir| {
            for i in 0..50 {
                let place = Some((format!("src/hang{i}.rs"), 1));
                let hang = Incident {
                    duration: Some(Duration::from_millis(300)),
                    ..Incident::new("hang", "frame", "layout", place, [None; 3], 7)
                };
                session.background(false, LIMIT);
                for _ in 0..QUEUE / 2 {
                    session.sender.send(Instant::now(), Line::Observed(Observation::Turn));
                }
                session.sender.incident(Instant::now(), hang, std::iter::empty());
                session.background(true, LIMIT);
                assert!(
                    live_report(dir).contains(&format!("src/hang{i}.rs:1")),
                    "hang {i} written on return"
                );
            }
        });
        assert_eq!(reports.len(), 1);
        assert!(reports[0].contains(" incident hang "), "{reports:?}");
        assert!(!reports[0].contains(" incident abort "), "{reports:?}");
        InputLog::parse(&reports[0]).expect("a replay reads it");
    }

    #[test]
    fn a_full_channel_drops_the_line_and_marks_the_file() {
        let (config, header) = fixture("full");
        fs::create_dir_all(&config.directory).expect("directory");
        let (_, mut file) = new_session(&config.directory).expect("session file");
        write_header(&config, &header, UNIX_EPOCH, &mut file).expect("header");
        let (tx, rx) = mpsc::sync_channel(1);
        let sender = Sender {
            tx,
            state: Arc::new(SessionState::default()),
            wall: UNIX_EPOCH,
        };
        let now = Instant::now();
        sender.send(
            now,
            Line::Incident(Incident::new("hang", "frame", "layout", None, [None; 3], 1)),
        );
        // No consumer exists yet, so a blocking send cannot finish.
        let (done, returned) = mpsc::channel();
        let producer = sender.clone();
        let attempt = std::thread::spawn(move || {
            producer.send(now, Line::Event(Event::Moved(1.0, 2.0)));
            done.send(()).ok();
        });
        returned
            .recv_timeout(Duration::from_secs(3))
            .expect("full channel did not block");
        attempt.join().expect("producer");
        assert!(sender.state.lossy.load(Relaxed));
        let state = Arc::clone(&sender.state);
        let dir = config.directory.clone();
        let worker = std::thread::spawn(move || write_session(&config, file, &rx, now, &state, CAP));
        sender.tx.send((now, Line::Finish)).expect("finish");
        worker.join().expect("worker").expect("write log");
        let reports = logs(&dir);
        let report = reports.first().expect("report");
        assert!(report.lines().any(|line| line == "lossy"));
        assert!(InputLog::parse(report).expect("parse lossy report").events.is_empty());
        fs::remove_dir_all(dir).expect("remove fixture");
    }

    #[test]
    fn a_truncated_session_keeps_incidents_and_reserves_its_trailer() {
        let (config, header) = fixture("truncated");
        let config = config.with_full_content();
        let dir = config.directory.clone();
        fs::create_dir_all(&dir).expect("directory");
        let (_, mut file) = new_session(&dir).expect("session file");
        write_header(&config, &header, UNIX_EPOCH, &mut file).expect("header");
        let (tx, rx) = mpsc::sync_channel(8);
        let now = Instant::now();
        let cap = INCIDENT_RESERVE.saturating_add(2048);
        for line in [
            Line::Event(Event::Moved(1.0, 2.0)),
            Line::Event(Event::Commit("x".repeat(4096))),
            Line::Event(Event::Moved(3.0, 4.0)),
            Line::Incident(Incident::new("hang", "frame", "layout", None, [None; 3], 1)),
            Line::Finish,
        ] {
            tx.send((now, line)).expect("queue");
        }
        write_session(&config, file, &rx, now, &SessionState::default(), cap).expect("write log");
        let logs = logs(&dir);
        let log = logs.first().expect("truncated report");
        assert!(log.len() < cap);
        let parsed = InputLog::parse(log).expect("parse report");
        let facts = parsed.field.expect("field facts");
        assert!(facts.truncated && facts.clean);
        assert_eq!(facts.diagnostics.len(), 1);
        assert_eq!(parsed.events.len(), 1);
        fs::remove_dir_all(dir).expect("remove fixture");
    }

    #[test]
    fn active_sessions_are_skipped_and_only_the_latest_two_for_a_signature_survive() {
        let (config, header) = fixture("retention");
        let active = Session::start(config.clone(), &header).expect("active session");
        for frame in 1..=3 {
            let session = Session::start(config.clone(), &header).expect("concurrent session");
            session.sender.send(
                Instant::now(),
                Line::Incident(Incident::new("hang", "frame", "layout", None, [None; 3], frame)),
            );
            session.finish();
        }
        active.finish();
        let reports = logs(&config.directory);
        assert_eq!(reports.len(), 2);
        assert!(
            reports
                .iter()
                .all(|r| r.contains(" incident hang ") && !r.contains(" incident abort ") && !r.contains("frame 1 "))
        );
        let index = Index::read(&config.directory).expect("index");
        assert_eq!(index.counts.values().copied().collect::<Vec<_>>(), vec![(3, 3)]);
        assert_eq!(index.sessions.len(), 2);
        fs::remove_dir_all(config.directory).expect("remove fixture");
    }

    #[test]
    fn a_sixty_millisecond_frame_records_one_hang_with_nine_reports() {
        let (config, header) = fixture("hang");
        let session = Session::start(config.clone(), &header).expect("session");
        enter_ui(Some(session.sender.clone()));
        for number in 1..=12 {
            let mut report = FrameReport {
                number,
                ..FrameReport::default()
            };
            if number == 12 {
                report.timings.layout = Duration::from_millis(60);
            }
            begin_frame();
            stage_frame(&report);
            finish_frame(0, Some(&report));
        }
        LIVE.with_borrow_mut(Option::take);
        session.finish();
        let reports = logs(&config.directory);
        let report = reports.first().expect("hang report");
        assert_eq!(report.lines().filter(|l| l.contains(" incident hang ")).count(), 1);
        assert_eq!(report.lines().filter(|l| l.contains(" report frame ")).count(), 9);
        assert!(report.contains("report frame 4 ") && report.contains("report frame 12 "));
        assert!(report.contains("phase layout"));
        assert_eq!(InputLog::parse(report).expect("parse report").observed.len(), 12);
        fs::remove_dir_all(config.directory).expect("remove fixture");
    }
}
