//! The local frame trace (D489): what the worker drains from the record pool, kept on disk so a session can be
//! read after the fact (`gui-trace`), whatever telemetry sent.
//!
//! A file is `<telemetry directory>/trace/<session>.gtrace`: a header line, then chunks of one tag byte, a
//! little-endian `u32` length and that many bytes:
//! - `F`: a frame block as drained (its `FrameRecord` first, [`Head::read`]);
//! - `P`: a present record ([`PRESENT_BYTES`]) then the display interval it was drawn at, `u64` ns;
//! - `W`: a wall anchor, session ns `u64` then Unix ms `u64`.
//!
//! On by default; `GUI_TRACE=off` switches it off. At most [`CAP_BYTES`] across sessions: the oldest session files
//! go first when a session starts.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::encode::{Head, JANK, PRESENT_BYTES};

/// The trace files' first line.
const MAGIC: &[u8] = b"gtrace 1\n";
/// The most the trace folder keeps, across sessions.
const CAP_BYTES: u64 = 256 * 1024 * 1024;
/// A file's extension.
const EXTENSION: &str = "gtrace";

/// The folder a telemetry directory keeps its traces in.
#[must_use]
pub fn folder(telemetry: &Path) -> PathBuf {
    telemetry.join("trace")
}

/// Appends one session's trace.
pub(crate) struct Writer {
    out: BufWriter<File>,
    failed: bool,
}

impl Writer {
    /// A new trace for `session` in `telemetry`'s trace folder; `None` when switched off or it cannot be made.
    pub(crate) fn open(telemetry: &Path, session: &str, app: &str) -> Option<Self> {
        if std::env::var("GUI_TRACE").is_ok_and(|v| v == "off") {
            return None;
        }
        let dir = folder(telemetry);
        fs::create_dir_all(&dir).ok()?;
        prune(&dir, CAP_BYTES);
        let file = File::create(dir.join(format!("{session}.{EXTENSION}"))).ok()?;
        let mut out = BufWriter::new(file);
        out.write_all(MAGIC).ok()?;
        out.write_all(format!("{app} {session}\n").as_bytes()).ok()?;
        Some(Self { out, failed: false })
    }

    fn chunk(&mut self, tag: u8, parts: &[&[u8]]) {
        if self.failed {
            return;
        }
        let len: usize = parts.iter().map(|p| p.len()).sum();
        let Ok(len) = u32::try_from(len) else { return };
        let mut write = || -> io::Result<()> {
            self.out.write_all(&[tag])?;
            self.out.write_all(&len.to_le_bytes())?;
            for p in parts {
                self.out.write_all(p)?;
            }
            Ok(())
        };
        if write().is_err() {
            self.failed = true;
        }
    }

    pub(crate) fn frame(&mut self, block: &[u8]) {
        self.chunk(b'F', &[block]);
    }

    pub(crate) fn present(&mut self, header: &[u8], interval_ns: u64) {
        self.chunk(b'P', &[header, &interval_ns.to_le_bytes()]);
    }

    pub(crate) fn wall(&mut self, from_ns: u64, epoch_ms: u64) {
        self.chunk(b'W', &[&from_ns.to_le_bytes(), &epoch_ms.to_le_bytes()]);
    }

    /// Hand what is buffered to the file (once per drain).
    pub(crate) fn flush(&mut self) {
        if !self.failed && self.out.flush().is_err() {
            self.failed = true;
        }
    }
}

/// Delete the oldest trace files until the folder holds at most `cap` bytes.
fn prune(dir: &Path, cap: u64) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == EXTENSION))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, len, path) in files {
        if total <= cap {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

/// The newest trace file in `dir` (a trace folder or a telemetry directory).
#[must_use]
pub fn newest(dir: &Path) -> Option<PathBuf> {
    let dir = if dir.join("trace").is_dir() {
        folder(dir)
    } else {
        dir.to_path_buf()
    };
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == EXTENSION))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

/// One present as the reader uses it.
#[derive(Clone, Copy, Debug, Default)]
struct Shown {
    flags: u8,
    gpu_ns: u32,
    target_ns: u64,
    drawing_ns: u64,
    submitted_ns: u64,
    shown_ns: u64,
    interval_ns: u64,
}

/// [`gui`]'s present flags the reader names.
pub(crate) const OFFSCREEN: u8 = 128;
const ESTIMATED: u8 = 8;

/// A trace file read back.
#[derive(Debug, Default)]
pub struct Trace {
    /// The header's app and session.
    pub label: String,
    frames: Vec<Head>,
    presents: Vec<Shown>,
    /// Chunks that did not read.
    unreadable: usize,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

impl Trace {
    /// Read the trace at `path`.
    ///
    /// # Errors
    /// When the file cannot be read or is not a trace.
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)?.read_to_end(&mut bytes)?;
        let rest = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not a gtrace file"))?;
        let line_end = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        let mut trace = Self {
            label: String::from_utf8_lossy(rest.get(..line_end).unwrap_or_default()).into_owned(),
            ..Self::default()
        };
        let mut at = line_end.saturating_add(1);
        while let (Some(&tag), Some(len)) = (rest.get(at), u32_at(rest, at.saturating_add(1))) {
            let start = at.saturating_add(5);
            let end = start.saturating_add(usize::try_from(len).unwrap_or(usize::MAX));
            let Some(body) = rest.get(start..end) else { break };
            match tag {
                b'F' => match Head::read(body) {
                    Some(head) => trace.frames.push(head),
                    None => trace.unreadable = trace.unreadable.saturating_add(1),
                },
                b'P' => match read_present(body) {
                    Some(p) => trace.presents.push(p),
                    None => trace.unreadable = trace.unreadable.saturating_add(1),
                },
                _ => {}
            }
            at = end;
        }
        trace.presents.sort_by_key(|p| p.drawing_ns);
        trace.frames.sort_by_key(|f| f.t0_ns);
        Ok(trace)
    }
}

fn read_present(body: &[u8]) -> Option<Shown> {
    let header = body.get(..PRESENT_BYTES)?;
    Some(Shown {
        flags: *header.get(1)?,
        gpu_ns: u32_at(header, 4)?,
        target_ns: u64_at(header, 24)?,
        drawing_ns: u64_at(header, 32)?,
        submitted_ns: u64_at(header, 40)?,
        shown_ns: u64_at(header, 48)?,
        interval_ns: u64_at(body, PRESENT_BYTES)?,
    })
}

/// Refresh intervals a present was late by: 0 on time.
fn late_by(p: &Shown) -> u64 {
    if p.interval_ns == 0 || p.shown_ns <= p.target_ns {
        return 0;
    }
    p.shown_ns
        .saturating_sub(p.target_ns)
        .saturating_add(p.interval_ns / 2)
        .checked_div(p.interval_ns)
        .unwrap_or(0)
}

fn percentile(sorted: &[u64], p: usize) -> u64 {
    let last = sorted.len().saturating_sub(1);
    let at = last.saturating_mul(p).checked_div(100).unwrap_or(0);
    sorted.get(at).copied().unwrap_or(0)
}

fn ms(ns: u64) -> String {
    let tenths_us = ns.checked_div(10_000).unwrap_or(0);
    format!("{}.{:02}", tenths_us / 100, tenths_us % 100)
}

/// The text report: frame rate, frame interval spread, late and not-shown presents, jank by cause, and the worst
/// frames.
#[must_use]
pub fn report(trace: &Trace) -> String {
    let mut out = format!("trace {}\n", trace.label);
    let on_screen: Vec<&Shown> = trace.presents.iter().filter(|p| p.flags & OFFSCREEN == 0).collect();
    let shown: Vec<&Shown> = on_screen.iter().copied().filter(|p| p.shown_ns != 0).collect();
    let not_shown = on_screen.len().saturating_sub(shown.len());
    let exact = shown.iter().filter(|p| p.flags & ESTIMATED == 0).count();
    let mut times: Vec<u64> = shown.iter().map(|p| p.shown_ns).collect();
    times.sort_unstable();
    let mut gaps: Vec<u64> = times
        .windows(2)
        .filter_map(|w| Some(w.get(1)?.saturating_sub(*w.first()?)))
        .collect();
    let span = times
        .last()
        .copied()
        .unwrap_or(0)
        .saturating_sub(times.first().copied().unwrap_or(0));
    gaps.sort_unstable();
    let interval = on_screen.iter().map(|p| p.interval_ns).max().unwrap_or(0);
    // Gaps over a quarter second are idle time between bursts, not frames.
    let busy: Vec<u64> = gaps.iter().copied().filter(|g| *g < 250_000_000).collect();
    let busy_ns: u64 = busy.iter().sum();
    let fps_x10 = u64::try_from(busy.len())
        .unwrap_or(0)
        .saturating_mul(10_000_000_000)
        .checked_div(busy_ns)
        .unwrap_or(0);
    out.push_str(&format!(
        "presents {}  shown {} ({} exact, {} estimated)  not shown {}  over {} s\n",
        on_screen.len(),
        shown.len(),
        exact,
        shown.len().saturating_sub(exact),
        not_shown,
        span / 1_000_000_000,
    ));
    out.push_str(&format!(
        "display interval {} ms  frame rate while drawing {}.{} fps\n",
        ms(interval),
        fps_x10 / 10,
        fps_x10 % 10
    ));
    out.push_str(&format!(
        "frame interval (shown to shown, idle gaps left out) p50 {} ms  p95 {} ms  p99 {} ms  max {} ms\n",
        ms(percentile(&busy, 50)),
        ms(percentile(&busy, 95)),
        ms(percentile(&busy, 99)),
        ms(busy.iter().max().copied().unwrap_or(0)),
    ));
    let late: Vec<u64> = shown.iter().map(|p| late_by(p)).collect();
    let late_frames = late.iter().filter(|l| **l > 0).count();
    out.push_str(&format!(
        "late presents {} of {} (refreshes missed {}, worst {})\n",
        late_frames,
        shown.len(),
        late.iter().sum::<u64>(),
        late.iter().max().copied().unwrap_or(0)
    ));
    let mut gpu: Vec<u64> = shown
        .iter()
        .filter(|p| p.gpu_ns != 0)
        .map(|p| u64::from(p.gpu_ns))
        .collect();
    gpu.sort_unstable();
    out.push_str(&format!(
        "GPU per frame p50 {} ms  p95 {} ms  max {} ms ({} timed)\n",
        ms(percentile(&gpu, 50)),
        ms(percentile(&gpu, 95)),
        ms(gpu.last().copied().unwrap_or(0)),
        gpu.len()
    ));
    let mut ui: Vec<u64> = trace.frames.iter().map(|f| f.ui_work_ns).collect();
    ui.sort_unstable();
    out.push_str(&format!(
        "UI frames {}  UI work p50 {} ms  p95 {} ms  max {} ms\n",
        trace.frames.len(),
        ms(percentile(&ui, 50)),
        ms(percentile(&ui, 95)),
        ms(ui.last().copied().unwrap_or(0))
    ));
    let mut jank = [0usize; JANK.len()];
    for f in &trace.frames {
        if let Some(n) = jank.get_mut(usize::from(f.jank)) {
            *n = n.saturating_add(1);
        }
    }
    let causes: Vec<String> = JANK
        .iter()
        .zip(jank)
        .skip(1)
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| format!("{name} {n}"))
        .collect();
    out.push_str(&format!(
        "UI frames that missed a refresh, by cause: {}\n",
        if causes.is_empty() {
            "none".to_owned()
        } else {
            causes.join(", ")
        }
    ));
    let mut worst: Vec<&Head> = trace.frames.iter().collect();
    worst.sort_by_key(|f| {
        std::cmp::Reverse(
            f.ui_work_ns
                .saturating_add(u64::from(f.render_ns))
                .saturating_add(u64::from(f.gpu_ns)),
        )
    });
    out.push_str("worst UI frames (frame, at ms from the first, UI ms, render ms, GPU ms, missed, cause):\n");
    let first = trace.frames.first().map_or(0, |f| f.t0_ns);
    for f in worst.iter().take(5) {
        out.push_str(&format!(
            "  #{} at {}  ui {}  render {}  gpu {}  missed {}  {}\n",
            f.frame,
            ms(f.t0_ns.saturating_sub(first)),
            ms(f.ui_work_ns),
            ms(u64::from(f.render_ns)),
            ms(u64::from(f.gpu_ns)),
            f.missed_vblanks,
            JANK.get(usize::from(f.jank)).copied().unwrap_or("?")
        ));
    }
    if trace.unreadable > 0 {
        out.push_str(&format!("unreadable chunks {}\n", trace.unreadable));
    }
    out
}

/// The trace as a Chrome trace event file for ui.perfetto.dev: UI frames, render (drawing to submit), GPU and the
/// display (each frame shown, late ones named), and a frame-interval counter.
#[must_use]
pub fn perfetto(trace: &Trace) -> Value {
    let us = |ns: u64| ns.checked_div(1_000).unwrap_or(0);
    let mut events = vec![
        json!({"ph": "M", "pid": 1, "name": "process_name", "args": {"name": trace.label}}),
        json!({"ph": "M", "pid": 1, "tid": 1, "name": "thread_name", "args": {"name": "UI"}}),
        json!({"ph": "M", "pid": 1, "tid": 2, "name": "thread_name", "args": {"name": "Render"}}),
        json!({"ph": "M", "pid": 1, "tid": 3, "name": "thread_name", "args": {"name": "GPU"}}),
        json!({"ph": "M", "pid": 1, "tid": 4, "name": "thread_name", "args": {"name": "Display"}}),
    ];
    for f in &trace.frames {
        let cause = JANK.get(usize::from(f.jank)).copied().unwrap_or("?");
        events.push(json!({
            "ph": "X", "pid": 1, "tid": 1, "ts": us(f.t0_ns), "dur": us(f.ui_work_ns).max(1),
            "name": if f.jank == 0 { "frame".to_owned() } else { format!("frame (missed: {cause})") },
            "args": {"frame": f.frame, "commit": f.commit, "missed_vblanks": f.missed_vblanks, "cause": cause,
                     "inputs": f.inputs, "input_to_shown_us": f.input_to_shown_us},
        }));
    }
    let mut last_shown = 0u64;
    for p in &trace.presents {
        if p.flags & OFFSCREEN != 0 {
            continue;
        }
        events.push(json!({
            "ph": "X", "pid": 1, "tid": 2, "ts": us(p.drawing_ns),
            "dur": us(p.submitted_ns.saturating_sub(p.drawing_ns)).max(1), "name": "draw",
        }));
        if p.gpu_ns != 0 {
            events.push(json!({
                "ph": "X", "pid": 1, "tid": 3, "ts": us(p.submitted_ns),
                "dur": us(u64::from(p.gpu_ns)).max(1), "name": "gpu",
            }));
        }
        if p.shown_ns == 0 {
            events
                .push(json!({"ph": "i", "s": "t", "pid": 1, "tid": 4, "ts": us(p.submitted_ns), "name": "not shown"}));
            continue;
        }
        let late = late_by(p);
        events.push(json!({
            "ph": "i", "s": "t", "pid": 1, "tid": 4, "ts": us(p.shown_ns),
            "name": if late == 0 { "shown".to_owned() } else { format!("shown late ({late} refreshes)") },
            "args": {"estimated": p.flags & ESTIMATED != 0, "late_refreshes": late},
        }));
        if last_shown != 0 {
            let gap = p.shown_ns.saturating_sub(last_shown);
            if gap < 250_000_000 {
                events.push(json!({
                    "ph": "C", "pid": 1, "ts": us(p.shown_ns), "name": "frame interval (us)",
                    "args": {"us": gap / 1_000},
                }));
            }
        }
        last_shown = last_shown.max(p.shown_ns);
    }
    json!({"traceEvents": events, "displayTimeUnit": "ms"})
}
