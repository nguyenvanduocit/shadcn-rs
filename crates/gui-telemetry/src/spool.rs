//! The spool (ADR-0051 §7): every outgoing log is written here before it is sent, and deleted once the intake
//! takes it, so what a run could not send (no network, an error, an exit mid-send) goes out with the next run.
//!
//! A file is one group of logs, one decorated log per line: a window's `window` and `frames` logs together, the
//! session log, or a batch of other logs. Its name orders it in time and says what it holds:
//! `<epoch ms>-<process tag>-<seq>-<kind><logs>.jsonl` (the logs it held when written; a group partly sent is
//! rewritten under the same name with only what the intake did not take). A file is written under a `.tmp` name and
//! renamed, so a reader never sees half of one; a `.tmp` counts towards the cap, and one a crash left is removed at
//! the next start and its logs counted as dropped. When the spool would pass [`SPOOL_BYTES`], the oldest window
//! groups go first, then the oldest of any kind; what is dropped is handed back to be counted.
//!
//! Two more files: `volume`, the day's bytes of the install's daily cap, read and written around every admission so
//! every worker of the install shares it; and `carry`, the drop counts a stopping worker could not send on, which
//! the next one takes.
//!
//! When the folder cannot be written, the spool holds its files in memory, within the same bound: logs still go
//! out, they just do not outlive the process.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::path::PathBuf;

use crate::volume::{DAY_BYTES, RECORDS_DAY_BYTES, SPOOL_BYTES};
use crate::worker::{Counters, Loss, is_window};

/// What a spooled group holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The session log.
    Session,
    /// A window's `window` and `frames` logs: dropped first when the spool is full.
    Window,
    /// Incidents and app events.
    Other,
    /// RUM intake events, one JSON object per line.
    Rum,
}

impl Kind {
    fn letter(self) -> char {
        match self {
            Self::Session => 's',
            Self::Window => 'w',
            Self::Other => 'o',
            Self::Rum => 'r',
        }
    }

    /// How far today's bytes may go when a group of this kind is charged (D574).
    fn day_bytes(self) -> u64 {
        match self {
            Self::Window | Self::Rum => RECORDS_DAY_BYTES,
            Self::Session | Self::Other => DAY_BYTES,
        }
    }
}

/// A spooled group: its name and size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) name: String,
    pub(crate) size: u64,
}

impl Item {
    pub(crate) fn is_rum(&self) -> bool {
        self.parts().is_some_and(|(kind, _)| kind == 'r')
    }

    fn is_window(&self) -> bool {
        self.parts().is_some_and(|(kind, _)| kind == 'w')
    }

    /// The logs it holds, from its name.
    pub(crate) fn logs(&self) -> u64 {
        self.parts().map_or(0, |(_, n)| n)
    }

    fn parts(&self) -> Option<(char, u64)> {
        let stem = self.name.strip_suffix(".jsonl")?;
        let last = stem.rsplit('-').next()?;
        let mut chars = last.chars();
        let kind = chars.next()?;
        Some((kind, chars.as_str().parse().ok()?))
    }
}

/// What a put did: whether its group was admitted, and the groups evicted to make room for it.
pub(crate) struct Put {
    pub(crate) admitted: bool,
    /// Evicted groups, each as the lines it still held: the caller counts them.
    pub(crate) dropped: Vec<Vec<String>>,
    /// Evicted window groups whose counts the spool already moved to `carry` ([`Spool::retire_window`]): their
    /// lines, so what they defined can be offered again (issue 901).
    pub(crate) retired: Vec<Vec<String>>,
}

pub(crate) struct Spool {
    /// `None` when the folder cannot be written: files are kept in `memory`.
    dir: Option<PathBuf>,
    /// Retain the configured path so a directory that recovers during the run can take the exit ledger.
    carry_dir: PathBuf,
    memory: BTreeMap<String, MemoryGroup>,
    /// Tells this process's files from another's written in the same millisecond.
    tag: String,
    seq: u64,
    cap: u64,
    /// The day (epoch days) and the bytes spooled on it, for D310's daily cap, when there is no folder to keep it in.
    day: (u64, u64),
    /// Tests: how many times this spool wrote the day's ledger.
    #[cfg(test)]
    pub(crate) day_writes: u64,
    /// Logs of the `.tmp` files a crash left, removed at the start: dropped, to be counted.
    stale: u64,
    stale_rum: u64,
}

struct MemoryGroup {
    kind: Kind,
    body: Vec<u8>,
    /// Prefix of the remaining group submitted without a definitive answer.
    offered: usize,
}

impl MemoryGroup {
    fn new(kind: Kind, body: String) -> Self {
        Self {
            kind,
            body: body.into_bytes(),
            offered: 0,
        }
    }
}

const DAY_FILE: &str = "volume";
const DAY_LOCK: &str = "volume.lock";
const DAY_PENDING: &str = "volume.tmp";
const CARRY_FILE: &str = "carry";
const TMP: &str = ".jsonl.tmp";

/// The stable sidecar serializes carry replacement across processes. The carry path
/// holds count lines and replay records, or an entire committed window awaiting its final rename.
struct Carry {
    _lock: Lock,
    dir: PathBuf,
    text: String,
}

impl Carry {
    fn replace(&self, text: &str) -> bool {
        let tmp = self.dir.join("carry.tmp");
        fs::write(&tmp, text).is_ok() && fs::rename(tmp, self.dir.join(CARRY_FILE)).is_ok()
    }

    /// Stage each complete replay group, then atomically trade its payload in carry for a publish marker.
    /// A crash before the trade restages the same bytes. After it, a missing stage means the rename already ran,
    /// even if a sender has since consumed the published group. Count lines stay in both ledger versions.
    fn publish_reoffers(&self) -> Option<()> {
        if !self
            .text
            .lines()
            .any(|s| s.starts_with("offer ") || s.starts_with("publish "))
        {
            return Some(());
        }
        let mut counts = String::new();
        let mut names = Vec::new();
        for row in self.text.lines() {
            let offer = row.strip_prefix("offer ").and_then(|s| s.split_once(' '));
            let name = if let Some((name, _)) = offer {
                name
            } else if let Some(name) = row.strip_prefix("publish ") {
                name
            } else {
                counts.push_str(row);
                counts.push('\n');
                continue;
            };
            if std::path::Path::new(name).file_name()?.to_str()? != name || !name.ends_with(".jsonl") {
                return None;
            }
            if let Some((_, payload)) = offer {
                let lines: Vec<String> = serde_json::from_str(payload).ok()?;
                fs::write(self.dir.join(format!("{name}.offer")), lines.join("\n") + "\n").ok()?;
            }
            names.push(name);
        }
        let mut markers = counts.clone();
        for name in &names {
            markers.push_str(&format!("publish {name}\n"));
        }
        if markers != self.text && !self.replace(&markers) {
            return None;
        }
        for name in names {
            let stage = self.dir.join(format!("{name}.offer"));
            if stage.try_exists().ok()? {
                let _claim = Claim::acquire(&self.dir, name)?;
                fs::rename(stage, self.dir.join(name)).ok()?;
            }
        }
        self.replace(&counts).then_some(())
    }
}

/// An OS lock on a sidecar keeps the claim valid across atomic group rewrites.
/// The OS releases it on process exit, including an abrupt exit.
pub(crate) struct Claim {
    _file: Lock,
    group: PathBuf,
    path: PathBuf,
}

impl Claim {
    fn acquire(dir: &std::path::Path, name: &str) -> Option<Self> {
        let path = dir.join(format!("{name}.lock"));
        let file = lock_file(&path)?;
        Some(Self {
            _file: file,
            group: dir.join(name),
            path,
        })
    }
}

/// An OS lock on one file, released before its descriptor closes (issue 1078). The lock belongs to the open file
/// description, which a child that another thread of the app spawns shares until it execs; closing our descriptor
/// alone would leave the lock held by that copy, and the next claimant would find it taken.
pub(crate) struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // The descriptor closes right after; an unlock that fails leaves the lock to that close.
        drop(self.0.unlock());
    }
}

fn open_lock(path: &std::path::Path) -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()
}

/// The lock on `path` if no one holds it now.
pub(crate) fn lock_file(path: &std::path::Path) -> Option<Lock> {
    let file = open_lock(path)?;
    file.try_lock().ok()?;
    Some(Lock(file))
}

/// How long an admission waits out another holder of the day's ledger: each holds it for one read and one write, so
/// a live holder is done well within it; a holder still in it after this is stopped, and the admission is denied.
const DAY_LOCK_TRIES: u32 = 100;

/// The lock on `path`, waiting out a holder's turn for up to [`DAY_LOCK_TRIES`] ms (issue 1078: contention is not a
/// reason to drop a log). Denied only past that, or on an I/O error.
fn lock_file_waiting(path: &std::path::Path) -> Option<Lock> {
    let file = open_lock(path)?;
    for _ in 0..DAY_LOCK_TRIES {
        match file.try_lock() {
            Ok(()) => return Some(Lock(file)),
            Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(1)),
            Err(std::fs::TryLockError::Error(_)) => return None,
        }
    }
    None
}

impl Drop for Claim {
    fn drop(&mut self) {
        // Group names are never reused after deletion. A contender with a descriptor
        // to this sidecar can only find the group gone once the lock is released.
        if matches!(self.group.try_exists(), Ok(false)) {
            drop(fs::remove_file(&self.path));
        }
    }
}

impl Spool {
    /// The spool in `dir` (made when missing), holding at most `cap` bytes. Writes a crash left half done are removed.
    pub(crate) fn new(dir: PathBuf, tag: String, cap: u64) -> Self {
        let carry_dir = dir;
        let dir = fs::create_dir_all(&carry_dir).is_ok().then(|| carry_dir.clone());
        let mut stale = 0u64;
        let mut stale_rum = 0u64;
        if let Some(entries) = dir.as_ref().and_then(|d| fs::read_dir(d).ok()) {
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if let Some(stem) = name.strip_suffix(".lock")
                    && stem.ends_with(".jsonl")
                    && let Some(dir) = &dir
                {
                    drop(Claim::acquire(dir, stem));
                }
                if let Some(stem) = name.strip_suffix(".tmp")
                    && name.ends_with(TMP)
                    && let Some(dir) = &dir
                    && let Some(_claim) = Claim::acquire(dir, stem)
                    && fs::remove_file(entry.path()).is_ok()
                    && !dir.join(stem).exists()
                {
                    let item = Item {
                        name: stem.to_owned(),
                        size: 0,
                    };
                    let count = if item.is_rum() { &mut stale_rum } else { &mut stale };
                    *count = count.saturating_add(item.logs().max(1));
                }
            }
        }
        let mut spool = Self {
            dir,
            carry_dir,
            memory: BTreeMap::new(),
            tag,
            seq: 0,
            cap,
            day: (0, 0),
            #[cfg(test)]
            day_writes: 0,
            stale,
            stale_rum,
        };
        // Finish a window whose owner died after replacing carry but before publication.
        if let Some(carry) = spool.lock_carry() {
            // A refused publication leaves its durable payload or publish marker for the next opener.
            let _published = carry.publish_reoffers();
            // Either temp can precede its commit point when the previous owner dies.
            for name in ["carry.next", "carry.tmp"] {
                drop(fs::remove_file(carry.dir.join(name)));
            }
        }
        spool
    }

    /// The logs of the half-written files removed at the start (once).
    pub(crate) fn take_stale(&mut self) -> u64 {
        std::mem::take(&mut self.stale)
    }

    pub(crate) fn take_stale_rum(&mut self) -> u64 {
        std::mem::take(&mut self.stale_rum)
    }

    /// The day's ledger: the folder's, which every worker of the install shares, else this spool's own.
    fn read_day(&self) -> Option<(u64, u64)> {
        let Some(dir) = &self.dir else { return Some(self.day) };
        let text = match fs::read_to_string(dir.join(DAY_FILE)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some((0, 0)),
            Err(_) => return None,
        };
        let (day, bytes) = text.trim().split_once(' ')?;
        Some((day.parse().ok()?, bytes.parse().ok()?))
    }

    fn write_day(&mut self, day: (u64, u64)) -> bool {
        #[cfg(test)]
        {
            self.day_writes = self.day_writes.saturating_add(1);
        }
        if let Some(dir) = &self.dir {
            let pending = dir.join(DAY_PENDING);
            return fs::write(&pending, format!("{} {}\n", day.0, day.1)).is_ok()
                && fs::rename(pending, dir.join(DAY_FILE)).is_ok();
        }
        self.day = day;
        true
    }

    fn lock_carry(&mut self) -> Option<Carry> {
        let dir = self.carry_dir.clone();
        let lock = open_lock(&dir.join("carry.lock"))?;
        lock.lock().ok()?;
        let lock = Lock(lock);
        let path = dir.join(CARRY_FILE);
        let retired = dir.join("carry.retired");
        if retired.try_exists().ok()? {
            let next = dir.join("carry.next");
            if next.try_exists().ok()? {
                fs::rename(next, &path).ok()?;
            }
            fs::remove_file(retired).ok()?;
        }
        let mut text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(_) => return None,
        };
        if text.starts_with('{') {
            let name = self.next_name(Kind::Window, text.lines().count(), crate::epoch_millis());
            let _claim = Claim::acquire(&dir, &name)?;
            fs::rename(path, dir.join(name)).ok()?;
            text.clear();
        }
        Some(Carry { _lock: lock, dir, text })
    }

    /// Retire window group `name`, which held `lines`, lost for `reason`, with its counts in the same commit. The
    /// definitions its logs carried for a session other than `owner` (the retiring worker's) have no live owner to
    /// offer them again, so they are counted in `dropped.pending_names` in that commit too, where a restart finds
    /// them (Codex r1 finding 2); `owner`'s own are the caller's to offer again.
    pub(crate) fn retire_window(&mut self, name: &str, lines: &[String], reason: Loss, owner: &str) -> bool {
        let counts = Counters::default();
        counts.lose(lines, reason);
        let mut foreign = 0u64;
        for line in lines {
            let Ok(log) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(line) else {
                continue;
            };
            if log.get("session_id").and_then(serde_json::Value::as_str) != Some(owner) {
                let carried = crate::window::Def::carried(&log).len();
                foreign = foreign.saturating_add(u64::try_from(carried).unwrap_or(u64::MAX));
            }
        }
        counts.add("pending_names", foreign);
        self.retire(name, &counts.carry())
    }

    /// The caller holds this group's claim. Renaming it out of the send queue
    /// commits the new count ledger. Recovery completes that rename exactly once.
    pub(crate) fn retire(&mut self, name: &str, counts: &str) -> bool {
        let Some(mut carry) = self.lock_carry() else {
            return false;
        };
        carry.text.push_str(counts);
        let next = carry.dir.join("carry.next");
        let retired = carry.dir.join("carry.retired");
        if fs::write(&next, carry.text).is_err() || fs::rename(carry.dir.join(name), &retired).is_err() {
            return false;
        }
        #[cfg(test)]
        crate::worker::conserve::checkpoint("refusal committed");
        if fs::rename(next, carry.dir.join(CARRY_FILE)).is_ok() {
            #[cfg(test)]
            crate::worker::conserve::checkpoint("refusal applied");
            drop(fs::remove_file(retired));
        }
        true
    }

    /// Keep `text` (`key count` lines) for the next worker, after what is kept already.
    pub(crate) fn add_carry(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return true;
        }
        self.lock_carry().is_some_and(|mut carry| {
            carry.text.push_str(text);
            carry.replace(&carry.text)
        })
    }

    /// The spool of telemetry's folder: `<dir>/spool`, at most [`SPOOL_BYTES`].
    pub(crate) fn in_folder(folder: &std::path::Path, tag: String) -> Self {
        Self::new(folder.join("spool"), tag, SPOOL_BYTES)
    }

    /// Whether a log of `bytes` that may use the whole day still fits it: [`Self::admit_day`] of one log.
    #[cfg(test)]
    pub(crate) fn take_day(&mut self, now_ms: u64, bytes: usize) -> bool {
        self.admit_day(now_ms, Kind::Other, |charge| charge(bytes))
    }

    /// `decide` which logs of `kind` go today (D310), on the epoch day of `now_ms`: it asks `charge` for each log's
    /// bytes, in order of interest, and is told whether they still fit the kind's part of the cap
    /// ([`Kind::day_bytes`]); those that do are counted against the one ledger. The
    /// ledger is read once and written once, however many logs it decides on: a file update for each stalled the
    /// worker long enough for the record pool to fill. `decide` runs under the ledger's lock, which other workers
    /// wait [`DAY_LOCK_TRIES`] ms for, so it only compares sizes: what it decides on is serialised before.
    ///
    /// Another holder's turn is waited out (issue 1078). An I/O error, or a holder stopped in its turn, admits
    /// nothing: `decide` runs again with every charge refused, so it must change nothing itself. The stable sidecar
    /// protects the ledger across replacement.
    pub(crate) fn admit_day<R>(
        &mut self,
        now_ms: u64,
        kind: Kind,
        decide: impl Fn(&mut dyn FnMut(usize) -> bool) -> R,
    ) -> R {
        self.charge_day(now_ms, kind.day_bytes(), &decide)
            .unwrap_or_else(|| decide(&mut |_| false))
    }

    /// [`Self::admit_day`] up to `most` bytes; `None` when the ledger could not be locked, read or written.
    fn charge_day<R>(
        &mut self,
        now_ms: u64,
        most: u64,
        decide: impl Fn(&mut dyn FnMut(usize) -> bool) -> R,
    ) -> Option<R> {
        let _claim = match &self.dir {
            Some(dir) => Some(lock_file_waiting(&dir.join(DAY_LOCK))?),
            None => None,
        };
        let today = now_ms.checked_div(86_400_000).unwrap_or(0);
        let (day, used) = self.read_day()?;
        // The ledger never moves back a day (issue 900): a worker whose clock still reads an earlier day than
        // another already charged (two clocks across midnight) charges the ledger's day, not a fresh one of its own.
        // That floor holds only within the skew it absorbs, one day (class 48): a ledger dated further ahead was
        // written by a clock that jumped, and keeping it would refuse every log until real time reached it.
        let current = day == today || day == today.saturating_add(1);
        let (day, mut used) = if current { (day, used) } else { (today, 0) };
        let mut charged = false;
        let decided = decide(&mut |bytes| {
            let after = used.saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
            let fits = after <= most;
            if fits {
                used = after;
                charged = true;
            }
            fits
        });
        (!charged || self.write_day((day, used))).then_some(decided)
    }

    /// Write `lines` (one log each) as a group of `kind`, at `now_ms`: the groups dropped to keep within the cap,
    /// each as the lines it still held, this group's own when it alone is over.
    #[cfg(test)]
    pub(crate) fn put(&mut self, kind: Kind, lines: &[String], now_ms: u64) -> Vec<Vec<String>> {
        let mut put = self.put_while_sending(kind, lines, now_ms, "", |_| false);
        if !put.admitted && !lines.is_empty() {
            put.dropped.push(lines.to_vec());
        }
        put.dropped
    }

    /// Write `lines` as a group of `kind`, as [`Self::put`], but never evict a group `sending` names (a POST holds
    /// it). The group itself, when not admitted, is the caller's to count. `owner` is the writer's session: a window
    /// group of another the room needs is retired with its definitions counted ([`Self::retire_window`]).
    pub(crate) fn put_while_sending(
        &mut self,
        kind: Kind,
        lines: &[String],
        now_ms: u64,
        owner: &str,
        sending: impl Fn(&str) -> bool,
    ) -> Put {
        let mut put = Put {
            admitted: false,
            dropped: Vec::new(),
            retired: Vec::new(),
        };
        if lines.is_empty() {
            return put;
        }
        let name = self.next_name(kind, lines.len(), now_ms);
        let mut body = String::with_capacity(
            lines
                .iter()
                .fold(0usize, |n, l| n.saturating_add(l.len()).saturating_add(1)),
        );
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        let size = u64::try_from(body.len()).unwrap_or(u64::MAX);
        if size > self.cap {
            return put;
        }
        let room = self.make_room(size, owner, sending, &mut put);
        let Some(room) = room else {
            return put;
        };
        put.admitted = true;
        let carry = if kind == Kind::Window { self.lock_carry() } else { None };
        let merged = carry.as_ref().filter(|c| !c.text.is_empty()).and_then(|c| {
            let first = lines.first()?;
            let window = crate::worker::with_carry(first, &c.text)?;
            let extra = window.len().saturating_sub(first.len());
            if u64::try_from(extra).ok()? > room || (extra > 0 && !self.admit_day(now_ms, kind, |charge| charge(extra)))
            {
                return None;
            }
            Some(window + body.get(first.len()..)?)
        });
        let _claim = match &self.dir {
            Some(dir) => match Claim::acquire(dir, &name) {
                Some(claim) => Some(claim),
                None => {
                    self.memory.insert(name, MemoryGroup::new(kind, body));
                    return put;
                }
            },
            None => None,
        };
        if let (Some(carry), Some(window)) = (carry, merged) {
            let tmp = carry.dir.join(format!("{name}.tmp"));
            let prepared = fs::write(&tmp, window).is_ok();
            #[cfg(test)]
            crate::worker::conserve::checkpoint("prepared");
            if prepared && fs::rename(tmp, carry.dir.join(CARRY_FILE)).is_ok() {
                #[cfg(test)]
                crate::worker::conserve::checkpoint("committed");
                // On failure the complete window remains the durable owner at carry.
                drop(fs::rename(carry.dir.join(CARRY_FILE), carry.dir.join(name)));
                #[cfg(test)]
                crate::worker::conserve::checkpoint("published");
                return put;
            }
        }
        if !self.write_group(&name, &body) {
            self.memory.insert(name, MemoryGroup::new(kind, body));
        }
        put
    }

    fn next_name(&mut self, kind: Kind, logs: usize, now_ms: u64) -> String {
        self.seq = self.seq.saturating_add(1);
        format!(
            "{now_ms:013}-{}-{:06}-{}{logs}.jsonl",
            self.tag,
            self.seq,
            kind.letter()
        )
    }

    /// Publish a complete group. Only the rename changes the durable original.
    fn write_group(&self, name: &str, body: &str) -> bool {
        let Some(dir) = &self.dir else { return false };
        let tmp = dir.join(format!("{name}.tmp"));
        if fs::write(&tmp, body).is_ok() && fs::rename(&tmp, dir.join(name)).is_ok() {
            return true;
        }
        drop(fs::remove_file(tmp));
        false
    }

    /// Group `name` now holds only `lines`, what of it the intake did not take (X2): none, and it is removed.
    pub(crate) fn rewrite(&mut self, name: &str, lines: &[String]) -> bool {
        if lines.is_empty() {
            return self.remove(name);
        }
        let mut body = String::new();
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        if let Some(group) = self.memory.get_mut(name) {
            group.body = body.into_bytes();
            group.offered = 0;
            true
        } else {
            self.write_group(name, &body)
        }
    }

    /// The bytes of `.tmp` files: writes in flight (this or another live worker's), which count towards the cap.
    fn tmp_bytes(&self) -> u64 {
        let Some(entries) = self.dir.as_ref().and_then(|d| fs::read_dir(d).ok()) else {
            return 0;
        };
        entries
            .flatten()
            .filter(|e| e.file_name().to_str().is_some_and(|n| n.ends_with(TMP)))
            .fold(0u64, |n, e| n.saturating_add(e.metadata().map_or(0, |m| m.len())))
    }

    /// Drop the oldest groups, windows first, until `incoming` more bytes fit, each into `put` as the lines it held:
    /// the room left, `None` when it cannot be made.
    fn make_room(&mut self, incoming: u64, owner: &str, sending: impl Fn(&str) -> bool, put: &mut Put) -> Option<u64> {
        let mut items = self.items();
        let mut total = items.iter().fold(incoming.saturating_add(self.tmp_bytes()), |n, i| {
            n.saturating_add(i.size)
        });
        items.sort_by_key(|item| !item.is_window());
        for item in items {
            if total <= self.cap {
                break;
            }
            // Memory fallback groups have no file lock. Their outstanding POST
            // must retain the same protection against eviction as a disk group.
            if sending(&item.name) || self.memory.get(&item.name).is_some_and(|group| group.offered > 0) {
                continue;
            }
            if let Some((claim, lines)) = self.claim(&item.name) {
                if claim.is_some() && item.is_window() && lines.first().is_some_and(|s| is_window(s)) {
                    if !self.retire_window(&item.name, &lines, Loss::Spool, owner) {
                        continue;
                    }
                    put.retired.push(lines);
                } else {
                    // Counted by the caller only once it is gone; one the disk keeps frees nothing.
                    if !self.remove(&item.name) {
                        continue;
                    }
                    put.dropped.push(lines);
                }
                total = total.saturating_sub(item.size);
            }
        }
        self.cap.checked_sub(total)
    }

    /// Every group waiting, oldest first.
    pub(crate) fn items(&self) -> Vec<Item> {
        let mut items: Vec<Item> = self
            .memory
            .iter()
            .map(|(name, group)| Item {
                name: name.clone(),
                size: u64::try_from(group.body.len()).unwrap_or(u64::MAX),
            })
            .collect();
        if let Some(entries) = self.dir.as_ref().and_then(|d| fs::read_dir(d).ok()) {
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if !name.ends_with(".jsonl") {
                    continue;
                }
                let size = entry.metadata().map_or(0, |m| m.len());
                items.push(Item { name, size });
            }
        }
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    /// A group's lines and the claim that must outlive any send, acknowledgement or eviction.
    pub(crate) fn claim(&self, name: &str) -> Option<(Option<Claim>, Vec<String>)> {
        let claim = if self.memory.contains_key(name) {
            None
        } else {
            Some(Claim::acquire(self.dir.as_ref()?, name)?)
        };
        Some((claim, self.read(name)?))
    }

    /// A group's lines; `None` when it is gone (another process sent it).
    fn read(&self, name: &str) -> Option<Vec<String>> {
        if let Some(group) = self.memory.get(name) {
            return Some(Self::lines(&group.body));
        }
        Some(Self::lines(&fs::read(self.dir.as_ref()?.join(name)).ok()?))
    }

    fn lines(body: &[u8]) -> Vec<String> {
        String::from_utf8_lossy(body)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn offered(&mut self, name: &str, logs: usize) {
        if let Some(group) = self.memory.get_mut(name) {
            group.offered = group.offered.max(logs);
        }
    }

    /// Append the unanswered prefix to the exit ledger. Only the unsubmitted tail is a known loss.
    pub(crate) fn pop_memory(&mut self, offers: &mut String) -> Option<(usize, Vec<String>)> {
        let (name, group) = self.memory.pop_first()?;
        let mut lines = Self::lines(&group.body);
        let unsent = lines.split_off(group.offered);
        if !lines.is_empty() {
            // Keep the original sort position and kind, with a fresh filename for this replay.
            let replay = format!(
                "{name}-{}-{}{}.jsonl",
                crate::rum::uuid(),
                group.kind.letter(),
                lines.len()
            );
            let payload = serde_json::Value::from(lines);
            offers.push_str(&format!("offer {replay} {payload}\n"));
        }
        Some((group.offered, unsent))
    }

    /// Delete a group: it was sent, or dropped.
    /// Remove group `name`. Whether it is gone: false when the disk refused, and the group stays to be tried again
    /// (a loss counts only once its group is gone, Codex r2).
    pub(crate) fn remove(&mut self, name: &str) -> bool {
        if self.memory.remove(name).is_some() {
            return true;
        }
        let Some(dir) = &self.dir else { return true };
        match fs::remove_file(dir.join(name)) {
            Ok(()) => true,
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder beside this test binary, in the build's own directory.
    fn folder(name: &str) -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let dir = exe
            .parent()
            .unwrap()
            .join("gui-telemetry-unit")
            .join(format!("{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        dir
    }

    fn lines(n: usize, size: usize) -> Vec<String> {
        (0..n)
            .map(|i| format!("{{\"n\":{i},\"pad\":\"{}\"}}", "x".repeat(size)))
            .collect()
    }

    /// The logs of the groups a put dropped.
    fn logs(dropped: Vec<Vec<String>>) -> usize {
        dropped.iter().map(Vec::len).sum()
    }

    #[test]
    fn restart_finishes_partial_reoffer_publication_once() {
        let dir = folder("reoffer-recovery");
        fs::create_dir_all(&dir).unwrap();
        let sent = "0000000000001-t-000001-s1.jsonl";
        let waiting = "0000000000002-t-000002-o1.jsonl";
        fs::write(
            dir.join(CARRY_FILE),
            format!("messages 4\npublish {sent}\npublish {waiting}\n"),
        )
        .unwrap();
        fs::write(dir.join(format!("{waiting}.offer")), "{\"id\":2}\n").unwrap();
        let mut spool = Spool::new(dir.clone(), "restart".into(), 3000);
        assert_eq!(spool.items().len(), 1);
        assert_eq!(spool.claim(waiting).unwrap().1, [r#"{"id":2}"#]);
        assert!(spool.remove(waiting));
        let again = Spool::new(dir.clone(), "again".into(), 3000);
        assert!(again.items().is_empty());
        assert_eq!(fs::read_to_string(dir.join(CARRY_FILE)).unwrap(), "messages 4\n");
    }

    /// Codex r2 (item 4), the eviction path: a group the disk will not remove is still held, so it is not handed back
    /// to be counted, and it frees no room.
    #[test]
    fn a_group_the_disk_will_not_remove_is_not_handed_back_as_dropped() {
        let dir = folder("unremovable");
        let mut spool = Spool::new(dir.clone(), "t".to_owned(), 3_000);
        assert!(spool.put(Kind::Other, &lines(1, 2000), 1).is_empty());
        let mut perms = fs::metadata(&dir).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dir, perms.clone()).unwrap();
        let put = spool.put_while_sending(Kind::Other, &lines(1, 2000), 2, "", |_| false);
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "a test gives back the folder it locked"
        )]
        perms.set_readonly(false);
        fs::set_permissions(&dir, perms).unwrap();
        assert!(put.dropped.is_empty(), "counted while still on disk");
        assert!(!put.admitted, "no room was made");
        assert_eq!(spool.items().len(), 1);
        drop(fs::remove_dir_all(dir));
    }

    /// D297: a full spool drops its oldest windows first, then the oldest of any kind, and hands back every log.
    #[test]
    fn a_full_spool_drops_the_oldest_windows_first_and_counts_them() {
        let dir = folder("full");
        let mut spool = Spool::new(dir.clone(), "t".to_owned(), 10_000);
        assert_eq!(logs(spool.put(Kind::Session, &lines(1, 1000), 1)), 0);
        assert_eq!(logs(spool.put(Kind::Window, &lines(2, 1500), 2)), 0);
        assert_eq!(logs(spool.put(Kind::Other, &lines(1, 1000), 3)), 0);
        assert_eq!(logs(spool.put(Kind::Window, &lines(2, 1500), 4)), 0);
        // Over the cap: the oldest window group (2 logs) goes, the session and incident stay.
        assert_eq!(spool.put(Kind::Window, &lines(2, 1500), 5), vec![lines(2, 1500)]);
        let names: Vec<String> = spool.items().into_iter().map(|i| i.name).collect();
        assert_eq!(names.len(), 4, "{names:?}");
        assert!(names.first().unwrap().ends_with("-s1.jsonl"), "{names:?}");
        assert!(names.iter().any(|n| n.ends_with("-o1.jsonl")), "{names:?}");
        // Both windows go before the session does.
        assert_eq!(logs(spool.put(Kind::Other, &lines(1, 6000), 6)), 4);
        assert!(spool.items().first().unwrap().name.ends_with("-s1.jsonl"));
        // No window left: the oldest of any kind goes next.
        assert_eq!(logs(spool.put(Kind::Other, &lines(1, 2000), 7)), 1);
        assert!(!spool.items().iter().any(|i| i.name.ends_with("-s1.jsonl")));
        // A group bigger than the whole spool is dropped itself, and nothing older for it.
        assert_eq!(spool.put(Kind::Window, &lines(3, 4000), 8), vec![lines(3, 4000)]);
        assert_eq!(spool.items().len(), 3);
        let total: u64 = spool.items().iter().map(|i| i.size).sum();
        assert!(total <= 10_000, "{total}");
        drop(fs::remove_dir_all(dir));
    }

    #[test]
    fn a_group_reads_back_and_survives_a_new_spool() {
        let dir = folder("reopen");
        let mut spool = Spool::new(dir.clone(), "a".to_owned(), SPOOL_BYTES);
        spool.put(Kind::Other, &["{\"a\":1}".to_owned(), "{\"b\":2}".to_owned()], 9);
        let again = Spool::new(dir.clone(), "b".to_owned(), SPOOL_BYTES);
        let items = again.items();
        assert_eq!(items.len(), 1);
        assert_eq!(items.first().unwrap().logs(), 2);
        assert_eq!(
            again.read(&items.first().unwrap().name).unwrap(),
            vec!["{\"a\":1}".to_owned(), "{\"b\":2}".to_owned()]
        );
        drop(fs::remove_dir_all(dir));
    }

    #[test]
    fn field_send_b_claim_is_recovered_after_process_exit() {
        use std::io::BufRead;
        use std::process::{Command, Stdio};

        let dir = folder("abandoned-claim");
        let mut spool = Spool::new(dir.clone(), "owner".to_owned(), SPOOL_BYTES);
        spool.put(Kind::Other, &lines(1, 10), 1);
        let name = spool.items().first().unwrap().name.clone();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "spool::tests::claim_in_child", "--nocapture"])
            .env("FIELD_SEND_B_CLAIM_DIR", &dir)
            .env("FIELD_SEND_B_CLAIM_NAME", &name)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = child.stdout.take().unwrap();
        let mut ready = false;
        for line in std::io::BufReader::new(output).lines() {
            if line.unwrap().contains("group claimed") {
                ready = true;
                break;
            }
        }
        assert!(ready);
        assert!(spool.claim(&name).is_none());
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        let mut reopened = Spool::new(dir.clone(), "next".to_owned(), SPOOL_BYTES);
        let (claim, got) = reopened.claim(&name).unwrap();
        assert_eq!(got, lines(1, 10));
        reopened.remove(&name);
        drop(claim);
        assert!(!dir.join(format!("{name}.lock")).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn claim_in_child() {
        if let (Some(dir), Ok(name)) = (
            std::env::var_os("FIELD_SEND_B_CLAIM_DIR"),
            std::env::var("FIELD_SEND_B_CLAIM_NAME"),
        ) {
            let _claim = Claim::acquire(&PathBuf::from(dir), &name).unwrap();
            println!("group claimed");
            std::thread::park_timeout(std::time::Duration::from_secs(10));
        }
    }

    #[test]
    fn an_unwritable_folder_spools_in_memory() {
        let file = folder("not-a-folder");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"a file where the folder would be").unwrap();
        let mut spool = Spool::new(file.join("spool"), "m".to_owned(), 1000);
        assert!(spool.put(Kind::Other, &["{}".to_owned()], 1).is_empty());
        let items = spool.items();
        assert_eq!(items.len(), 1);
        spool.remove(&items.first().unwrap().name);
        assert!(spool.items().is_empty());
        drop(fs::remove_file(file));
    }

    #[test]
    fn the_daily_cap_holds_and_resets_the_next_day() {
        let dir = folder("day");
        let mut spool = Spool::new(dir.clone(), "d".to_owned(), SPOOL_BYTES);
        let day = 86_400_000u64;
        let half = usize::try_from(DAY_BYTES / 2).unwrap();
        assert!(spool.take_day(day, half));
        assert!(spool.take_day(day, half));
        assert!(!spool.take_day(day, 1), "the cap is reached");
        // It is kept across a restart.
        let mut again = Spool::new(dir.clone(), "e".to_owned(), SPOOL_BYTES);
        assert!(!again.take_day(day.saturating_add(1), 1));
        assert!(again.take_day(day.saturating_mul(2), 1), "a new day");
        drop(fs::remove_dir_all(dir));
    }

    /// Many logs decided in one charge: each is judged by what those before it left, the ledger is written once, and
    /// one that cannot be written admits none of them.
    #[test]
    fn one_charge_decides_many_logs_or_admits_none() {
        let dir = folder("day-many");
        let mut spool = Spool::new(dir.clone(), "m".to_owned(), SPOOL_BYTES);
        let day = 86_400_000u64;
        assert!(spool.take_day(day, usize::try_from(DAY_BYTES - 9).unwrap()));
        let before = spool.day_writes;
        let decide = |charge: &mut dyn FnMut(usize) -> bool| [5, 10, 3].map(&mut *charge);
        // The ledger's replacement cannot be written: its name is taken by a folder.
        fs::create_dir(dir.join(DAY_PENDING)).unwrap();
        assert_eq!(spool.admit_day(day, Kind::Other, decide), [false; 3]);
        assert_eq!(spool.read_day(), Some((1, DAY_BYTES - 9)));
        fs::remove_dir(dir.join(DAY_PENDING)).unwrap();
        assert_eq!(spool.admit_day(day, Kind::Other, decide), [true, false, true]);
        assert_eq!(spool.read_day(), Some((1, DAY_BYTES - 1)));
        assert_eq!(spool.day_writes, before + 2, "one write for each charge of three logs");
        drop(fs::remove_dir_all(dir));
    }

    /// Issue 900, class 43 (floor at the record): across midnight a worker whose clock still reads yesterday
    /// charges the ledger's day; it never moves the ledger back, which would reopen today's budget.
    #[test]
    fn class43_a_stale_worker_cannot_reopen_todays_budget() {
        let dir = folder("stale-day");
        let mut old = Spool::new(dir.clone(), "old".into(), SPOOL_BYTES);
        let mut new = Spool::new(dir.clone(), "new".into(), SPOOL_BYTES);
        let midnight = 2 * 86_400_000;
        assert!(new.take_day(midnight, usize::try_from(DAY_BYTES).unwrap()));
        assert!(!old.take_day(midnight - 1, 1), "today's budget is spent");
        assert!(!new.take_day(midnight + 1, 1), "the ledger moved back a day");
        assert_eq!(new.read_day(), Some((2, DAY_BYTES)));
        // Before midnight on both clocks, a ledger still on yesterday resets as before.
        let mut fresh = Spool::new(folder("stale-day-fresh"), "f".into(), SPOOL_BYTES);
        assert!(fresh.take_day(midnight - 1, 10));
        assert!(fresh.take_day(midnight, usize::try_from(DAY_BYTES).unwrap()));
        drop(fs::remove_dir_all(dir));
    }

    use crate::testkit::while_spawning;

    /// Issue 1078, class 25 (contention): a lock closed without being released stays held by the copy of its
    /// descriptor a child spawned meanwhile holds until it execs, so the next admission found the ledger taken and
    /// dropped its log as volume, far below the cap. Release is explicit; a holder's brief turn is waited out.
    #[test]
    fn class25_a_spawning_thread_never_turns_admission_into_a_volume_drop() {
        let dir = folder("spawning-day");
        let mut spool = Spool::new(dir.clone(), "spawn".into(), SPOOL_BYTES);
        let denied = while_spawning(|| (0..20_000).filter(|_| !spool.take_day(86_400_000, 1)).count());
        assert_eq!(denied, 0, "admissions denied below the cap");
        assert_eq!(spool.read_day(), Some((1, 20_000)));
        drop(fs::remove_dir_all(dir));
    }

    /// Issue 1078: the same for a group's claim, released before its sidecar is closed: a claim given back is free
    /// to the next claimant at once, child or no child.
    #[test]
    fn class25_a_spawning_thread_never_holds_a_released_claim() {
        let dir = folder("spawning-claim");
        let mut spool = Spool::new(dir.clone(), "spawn".into(), SPOOL_BYTES);
        let lines = lines(1, 8);
        let put = spool.put_while_sending(Kind::Other, &lines, 1, "", |_| false);
        assert!(put.admitted);
        let name = spool.items()[0].name.clone();
        let refused = while_spawning(|| {
            (0..5_000)
                .filter(|_| spool.claim(&name).and_then(|(claim, _)| claim).is_none())
                .count()
        });
        assert_eq!(refused, 0, "claims refused with no other claimant");
        drop(fs::remove_dir_all(dir));
    }

    /// Class 48 (a floor that trusts a record from a clock that can jump): the ledger's day is kept only within the
    /// skew it absorbs, one day ahead. A ledger a clock set a year ahead wrote resets, or every log of the install
    /// would be dropped as volume until real time reached it.
    #[test]
    fn class48_a_ledger_dated_past_tomorrow_resets() {
        let day = 86_400_000u64;
        let today = 100u64;
        let full = usize::try_from(DAY_BYTES).unwrap();
        for (ahead, kept) in [(1u64, true), (2, false), (365, false)] {
            let dir = folder(&format!("ahead-{ahead}"));
            let mut skewed = Spool::new(dir.clone(), "skewed".into(), SPOOL_BYTES);
            assert!(skewed.take_day((today + ahead) * day, full));
            let mut worker = Spool::new(dir.clone(), "w".into(), SPOOL_BYTES);
            assert_eq!(
                worker.take_day(today * day, 1),
                !kept,
                "{ahead} days ahead: the ledger is {}",
                if kept { "kept" } else { "reset" }
            );
            let expected = if kept { (today + ahead, DAY_BYTES) } else { (today, 1) };
            assert_eq!(worker.read_day(), Some(expected));
            drop(fs::remove_dir_all(dir));
        }
    }

    /// A holder stopped in its turn denies admission within the bound; one that gives the ledger back inside it is
    /// waited out (issue 1078), and the admission is charged.
    #[test]
    fn field_send_b_daily_cap_waits_out_a_holders_turn_and_no_longer() {
        let dir = folder("contended-volume");
        let spool = Spool::new(dir.clone(), "contended".to_owned(), SPOOL_BYTES);
        let lock = lock_file(&dir.join(DAY_LOCK)).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            let mut spool = spool;
            tx.send(spool.take_day(86_400_000, 1)).unwrap();
            wait.recv().unwrap();
            tx.send(spool.take_day(86_400_000, 1)).unwrap();
        });
        let stopped = rx.recv_timeout(std::time::Duration::from_secs(5));
        assert_eq!(stopped, Ok(false), "a holder stopped past the bound denies");
        go.send(()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        drop(lock);
        let turn = rx.recv_timeout(std::time::Duration::from_secs(5));
        worker.join().unwrap();
        assert_eq!(turn, Ok(true), "a holder's brief turn is waited out");
        drop(fs::remove_dir_all(dir));
    }

    /// X5: two live spools of one install share its daily cap: each reads the ledger the other wrote.
    #[test]
    fn live_spools_share_the_daily_cap() {
        let dir = folder("day-shared");
        let day = 86_400_000u64;
        let mut first = Spool::new(dir.clone(), "f".to_owned(), SPOOL_BYTES);
        let mut second = Spool::new(dir.clone(), "g".to_owned(), SPOOL_BYTES);
        let most = usize::try_from(DAY_BYTES).unwrap();
        assert!(first.take_day(day, most.saturating_sub(10)));
        assert!(!second.take_day(day, 11), "the second sees what the first spent");
        assert!(second.take_day(day, 10));
        assert!(!first.take_day(day, 1));
        drop(fs::remove_dir_all(dir));
    }

    /// X2: a group partly sent is rewritten with what is left; X4: a half-written file a crash left is removed at the
    /// next start and its logs counted.
    #[test]
    fn a_partly_sent_group_keeps_the_rest_and_stale_writes_go() {
        let dir = folder("rewrite");
        let mut spool = Spool::new(dir.clone(), "r".to_owned(), SPOOL_BYTES);
        spool.put(Kind::Other, &lines(3, 10), 1);
        let name = spool.items().first().unwrap().name.clone();
        spool.rewrite(&name, &lines(3, 10)[2..]);
        assert_eq!(spool.read(&name).unwrap(), lines(3, 10)[2..].to_vec());
        fs::write(dir.join("0000000000002-x-000001-w7.jsonl.tmp"), "{\"half\":").unwrap();
        let mut again = Spool::new(dir.clone(), "s".to_owned(), SPOOL_BYTES);
        assert_eq!(again.take_stale(), 7);
        assert!(!dir.join("0000000000002-x-000001-w7.jsonl.tmp").exists());
        drop(fs::remove_dir_all(dir));
    }
}
