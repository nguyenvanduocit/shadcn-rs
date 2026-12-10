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

use crate::volume::{DAY_BYTES, SPOOL_BYTES};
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

pub(crate) struct Spool {
    /// `None` when the folder cannot be written: files are kept in `memory`.
    dir: Option<PathBuf>,
    memory: BTreeMap<String, Vec<u8>>,
    /// Tells this process's files from another's written in the same millisecond.
    tag: String,
    seq: u64,
    cap: u64,
    /// The day (epoch days) and the bytes spooled on it, for D310's daily cap, when there is no folder to keep it in.
    day: (u64, u64),
    /// Logs of the `.tmp` files a crash left, removed at the start: dropped, to be counted.
    stale: u64,
    stale_rum: u64,
}

const DAY_FILE: &str = "volume";
const DAY_LOCK: &str = "volume.lock";
const DAY_PENDING: &str = "volume.tmp";
const CARRY_FILE: &str = "carry";
const TMP: &str = ".jsonl.tmp";

/// The stable sidecar serializes carry replacement across processes. The carry path
/// holds either count lines or an entire committed window awaiting its final rename.
struct Carry {
    _lock: File,
    dir: PathBuf,
    text: String,
}

impl Carry {
    fn replace(&self, text: &str) -> bool {
        let tmp = self.dir.join("carry.tmp");
        fs::write(&tmp, text).is_ok() && fs::rename(tmp, self.dir.join(CARRY_FILE)).is_ok()
    }
}

/// An OS lock on a sidecar keeps the claim valid across atomic group rewrites.
/// The OS releases it on process exit, including an abrupt exit.
pub(crate) struct Claim {
    _file: File,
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

fn lock_file(path: &std::path::Path) -> Option<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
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
        let dir = fs::create_dir_all(&dir).is_ok().then_some(dir);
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
            memory: BTreeMap::new(),
            tag,
            seq: 0,
            cap,
            day: (0, 0),
            stale,
            stale_rum,
        };
        // Finish a window whose owner died after replacing carry but before publication.
        if let Some(carry) = spool.lock_carry() {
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
        if let Some(dir) = &self.dir {
            let pending = dir.join(DAY_PENDING);
            return fs::write(&pending, format!("{} {}\n", day.0, day.1)).is_ok()
                && fs::rename(pending, dir.join(DAY_FILE)).is_ok();
        }
        self.day = day;
        true
    }

    fn lock_carry(&mut self) -> Option<Carry> {
        let dir = self.dir.clone()?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("carry.lock"))
            .ok()?;
        lock.lock().ok()?;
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

    pub(crate) fn retire_window(&mut self, name: &str, lines: &[String], reason: Loss) -> bool {
        let counts = Counters::default();
        counts.lose(lines, reason);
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
    pub(crate) fn add_carry(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(mut carry) = self.lock_carry() {
            carry.text.push_str(text);
            carry.replace(&carry.text);
        }
    }

    /// The spool of telemetry's folder: `<dir>/spool`, at most [`SPOOL_BYTES`].
    pub(crate) fn in_folder(folder: &std::path::Path, tag: String) -> Self {
        Self::new(folder.join("spool"), tag, SPOOL_BYTES)
    }

    /// Whether a log of `bytes` still fits today's cap (D310), on the epoch day of `now_ms`; counted against it when it
    /// does. Contention and I/O errors deny admission. The stable sidecar protects the ledger across replacement.
    pub(crate) fn take_day(&mut self, now_ms: u64, bytes: usize) -> bool {
        let _claim = if let Some(dir) = &self.dir {
            let Some(file) = lock_file(&dir.join(DAY_LOCK)) else {
                return false;
            };
            Some(file)
        } else {
            None
        };
        let today = now_ms.checked_div(86_400_000).unwrap_or(0);
        let Some((day, used)) = self.read_day() else {
            return false;
        };
        let used = if day == today { used } else { 0 };
        let after = used.saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
        if after > DAY_BYTES {
            return false;
        }
        self.write_day((today, after))
    }

    /// Write `lines` (one log each) as a group of `kind`, at `now_ms`: the groups dropped to keep within the cap,
    /// each as the lines it still held, this group's own when it alone is over.
    #[cfg(test)]
    pub(crate) fn put(&mut self, kind: Kind, lines: &[String], now_ms: u64) -> Vec<Vec<String>> {
        self.put_while_sending(kind, lines, now_ms, None)
    }

    pub(crate) fn put_while_sending(
        &mut self,
        kind: Kind,
        lines: &[String],
        now_ms: u64,
        sending: Option<&str>,
    ) -> Vec<Vec<String>> {
        if lines.is_empty() {
            return Vec::new();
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
            return vec![lines.to_vec()];
        }
        let (room, mut dropped) = self.make_room(size, sending);
        let Some(room) = room else {
            dropped.push(lines.to_vec());
            return dropped;
        };
        let carry = if kind == Kind::Window { self.lock_carry() } else { None };
        let merged = carry.as_ref().filter(|c| !c.text.is_empty()).and_then(|c| {
            let first = lines.first()?;
            let window = crate::worker::with_carry(first, &c.text)?;
            let extra = window.len().saturating_sub(first.len());
            if u64::try_from(extra).ok()? > room || (extra > 0 && !self.take_day(now_ms, extra)) {
                return None;
            }
            Some(window + body.get(first.len()..)?)
        });
        let _claim = match &self.dir {
            Some(dir) => match Claim::acquire(dir, &name) {
                Some(claim) => Some(claim),
                None => {
                    self.memory.insert(name, body.into_bytes());
                    return dropped;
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
                return dropped;
            }
        }
        self.write(name, body);
        dropped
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

    /// Write group `name` whole (a `.tmp`, then renamed over it), or keep it in memory when the folder fails.
    fn write(&mut self, name: String, body: String) {
        let written = match &self.dir {
            Some(dir) => {
                let tmp = dir.join(format!("{name}.tmp"));
                fs::write(&tmp, body.as_bytes()).is_ok() && fs::rename(&tmp, dir.join(&name)).is_ok()
            }
            None => false,
        };
        if !written {
            if let Some(dir) = &self.dir {
                drop(fs::remove_file(dir.join(format!("{name}.tmp"))));
                // A copy on disk would be sent besides the one in memory.
                drop(fs::remove_file(dir.join(&name)));
            }
            self.memory.insert(name, body.into_bytes());
        }
    }

    /// Group `name` now holds only `lines`, what of it the intake did not take (X2): none, and it is removed.
    pub(crate) fn rewrite(&mut self, name: &str, lines: &[String]) {
        if lines.is_empty() {
            self.remove(name);
            return;
        }
        let mut body = String::new();
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        if self.memory.contains_key(name) {
            self.memory.insert(name.to_owned(), body.into_bytes());
        } else {
            self.write(name.to_owned(), body);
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

    /// Drop the oldest groups, windows first, until `incoming` more bytes fit: each dropped group's lines.
    fn make_room(&mut self, incoming: u64, sending: Option<&str>) -> (Option<u64>, Vec<Vec<String>>) {
        let mut items = self.items();
        let mut total = items.iter().fold(incoming.saturating_add(self.tmp_bytes()), |n, i| {
            n.saturating_add(i.size)
        });
        let mut dropped = Vec::new();
        items.sort_by_key(|item| !item.is_window());
        for item in items {
            if total <= self.cap {
                break;
            }
            // Memory fallback groups have no file lock. Their outstanding POST
            // must retain the same protection against eviction as a disk group.
            if Some(item.name.as_str()) == sending {
                continue;
            }
            if let Some((claim, lines)) = self.claim(&item.name) {
                if claim.is_some() && item.is_window() && lines.first().is_some_and(|s| is_window(s)) {
                    if !self.retire_window(&item.name, &lines, Loss::Spool) {
                        continue;
                    }
                } else {
                    dropped.push(lines);
                    self.remove(&item.name);
                }
                total = total.saturating_sub(item.size);
            }
        }
        (self.cap.checked_sub(total), dropped)
    }

    /// Every group waiting, oldest first.
    pub(crate) fn items(&self) -> Vec<Item> {
        let mut items: Vec<Item> = self
            .memory
            .iter()
            .map(|(name, body)| Item {
                name: name.clone(),
                size: u64::try_from(body.len()).unwrap_or(u64::MAX),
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
        let bytes = match self.memory.get(name) {
            Some(body) => body.clone(),
            None => fs::read(self.dir.as_ref()?.join(name)).ok()?,
        };
        let text = String::from_utf8_lossy(&bytes);
        Some(
            text.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_owned)
                .collect(),
        )
    }

    /// Delete a group: it was sent, or dropped.
    pub(crate) fn remove(&mut self, name: &str) {
        if self.memory.remove(name).is_none()
            && let Some(dir) = &self.dir
        {
            drop(fs::remove_file(dir.join(name)));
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

    #[test]
    fn field_send_b_daily_cap_denies_contended_admission_without_waiting() {
        let dir = folder("contended-volume");
        let spool = Spool::new(dir.clone(), "contended".to_owned(), SPOOL_BYTES);
        let lock = lock_file(&dir.join(DAY_LOCK)).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut spool = spool;
            tx.send(spool.take_day(86_400_000, 1)).unwrap();
        });
        let result = rx.recv_timeout(std::time::Duration::from_secs(1));
        drop(lock);
        worker.join().unwrap();
        assert_eq!(result, Ok(false));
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
