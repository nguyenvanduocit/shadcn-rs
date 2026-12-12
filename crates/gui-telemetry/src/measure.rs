//! FIELD-SEND-VOLUME (D310): the bytes a busy 120 Hz session sends per active minute.
//!
//! Each case draws its interaction in a scenario on this thread with a profile pool attached, and keeps the blocks
//! the engine wrote. A minute at 120 Hz is then replayed through the collector's [`Windows`] (7,200 frames, the
//! captured blocks in turn, their `t0_ns` rewritten to the 120 Hz grid), every log decorated as the worker sends it.
//! Per case it prints `FIELD-DELTA-MEASURE` with the bytes of logs per active minute, the frames the minute held, sent
//! and left unsent, and asserts the minute within [`ACTIVE_MINUTE_BYTES`].
//!
//! The records' times come from a seeded model on the span clock, and the window log's machine facts are pinned, so a
//! case sends the same bytes every run (issue 925, D388); the host's real clock is recorded, not gated
//! (`FIELD_DELTA_REAL=1`).

use std::sync::Arc;

use gui::prelude::*;
use gui::profile::Feed;
use gui::{Color, Element, ListState, Scenario, Signal, div, once, text};

use crate::encode;
use crate::volume::{ACTIVE_MINUTE_BYTES, WINDOW_NS};
use crate::window::Windows;
use crate::worker::{Counters, decorate};

/// Preserve a full 120 Hz window of distinct blocks before repeating.
const CAPTURED: u32 = 1_200;
/// A minute at 120 Hz.
const FRAMES: u64 = 7_200;
const FRAME_NS: u64 = 8_333_333;
/// App Data's rows (D300's field shape: ~420 nodes, ~610 timed ops).
const APP_ROWS: u32 = 38;
/// The app and session every log is decorated with, as the worker does.
const APP: gui::field::App =
    gui::field::App::new("measure-app", "1.0.0").commit(Some("a-forty-character-commit-of-this-length-"));
const SESSION: &str = "01234567-89ab-cdef-0123-456789abcdef";

/// The span clock a capture reads (issue 925). Its times are the records' only input that is not the workload: on
/// the real clock a minute's bytes were the machine's load (a quiet machine sent all of App Data, a busy one 5,736 of
/// 7,200 frames), because the times are most of a blob after deflate. Each read advances by a seeded step, so a case
/// writes the same records every run, with the low-bit noise of real times.
mod scripted {
    use std::cell::{Cell, RefCell};

    use gui::testing::Rng;

    /// The model's seed.
    const SEED: u64 = 925;

    /// How the time between two reads of the span clock is drawn: `base` ticks plus a jitter below `jitter`.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Model {
        pub(super) base: u64,
        pub(super) jitter: u64,
    }

    impl Model {
        /// The gate's model (D388): calibrated once, seed 925, so App Data sends at least what the quiet-machine
        /// real-clock capture sent. Calibration, 2026-12-11 (Apple silicon, 24 MHz timebase, release, load 6 on 10
        /// cores), bytes per active minute as Idle / Scrolling / App Data: real clock 32,092 / 231,176 / 453,193;
        /// {base 2, jitter 64} 75,034 / 322,676 / 397,747; {4, 128} 82,871 / 360,874 / 433,601; {4, 256} (this)
        /// 89,174 / 386,361 / 469,082, every case 7,200 of 7,200 frames sent; {8, 512} 94,105 / 409,587 / 501,238.
        /// Since TELEMETRY-DATA-LOSS (2026-12-12: a names delta starts where the last window's offer ended, issue 901)
        /// this model sends 88,278 / 383,556 / 466,066, still every frame. These numbers are a release build's: a
        /// debug build reads the span clock at other points, so the model's numbers are compared in release, as
        /// `docs/m10/measures.tsv` records them.
        /// Recalibrate if the quiet real-clock record passes this model's App Data by more than 20% (D388).
        pub(super) const CALIBRATED: Self = Self { base: 4, jitter: 256 };
        /// The worst case (D388): every interval full-entropy over 16 bits of ticks (up to 2.7 ms on a 24 MHz
        /// timebase), far noisier than any host.
        pub(super) const FULL_ENTROPY: Self = Self {
            base: 1,
            jitter: 1 << 16,
        };
    }

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
        static RNG: RefCell<Option<(Rng, Model)>> = const { RefCell::new(None) };
    }

    fn read() -> u64 {
        let step = RNG.with_borrow_mut(|r| {
            r.as_mut()
                .map_or(1, |(rng, m)| m.base.saturating_add(rng.below(m.jitter)))
        });
        let now = NOW.get().saturating_add(step);
        NOW.set(now);
        now
    }

    /// This thread's spans read the scripted clock, from its start, until the guard drops.
    pub(super) struct Clock;

    impl Clock {
        pub(super) fn start(model: Model) -> Self {
            NOW.set(1 << 32);
            RNG.set(Some((Rng::new(SEED), model)));
            gui::profile::set_span_clock(Some(read));
            Self
        }
    }

    impl Drop for Clock {
        fn drop(&mut self) {
            gui::profile::set_span_clock(None);
            RNG.set(None);
        }
    }
}

/// What the pool holds so far: its blocks, and its name deltas folded into `windows`.
fn drain(feed: &mut Feed, windows: &mut Windows, blocks: &mut Vec<Vec<u8>>) {
    feed.drain(|b, _| blocks.push(b.to_vec()));
    feed.names(|delta| windows.name(delta));
}

fn idle() -> Element {
    div()
        .width(300.0)
        .children((0..20).map(|i| text(format!("line {i}"))))
        .into_element()
}

fn scroll(state: ListState) -> Element {
    div()
        .width(300.0)
        .child(
            gui::virtual_each(
                &state,
                || 10_000,
                |i| i,
                |row| {
                    div()
                        .height(24.0)
                        .child(text(format!("row {}", row.key())))
                        .into_element()
                },
            )
            .height(400.0),
        )
        .into_element()
}

/// One App Data row: a label, a changing value, three texts reading the tick, five cells with bound styles.
fn app_row(i: u32, value: Signal<u32>, tick: Signal<u32>) -> Element {
    once::component(move || {
        let shade = move || {
            if tick.get() & 1 == 0 {
                Color::WHITE
            } else {
                Color::hex(0x00f4_f4f5)
            }
        };
        div()
            .height(20.0)
            .background(shade)
            .child(text(format!("r{i}")))
            .child(gui::text_bound(move || format!("{}", value.get())))
            .children((0..3).map(move |c| {
                gui::text_bound(move || {
                    tick.get();
                    format!("c{c}")
                })
            }))
            .children((0..5).map(move |_| {
                div()
                    .width(12.0)
                    .height(12.0)
                    .background(shade)
                    .opacity(move || if tick.get().checked_rem(3) == Some(0) { 1.0 } else { 0.9 })
            }))
    })
    .named("Row")
    .key(u64::from(i))
    .into_element()
}

fn app_data() -> Element {
    once::component(|| {
        let tick = Signal::labeled("tick", 0_u32);
        let values: Vec<Signal<u32>> = (0..APP_ROWS).map(|_| Signal::labeled("row value", 0)).collect();
        let rows = values.clone();
        div()
            .width(600.0)
            .child(
                div()
                    .width(80.0)
                    .height(24.0)
                    .child(text("refresh"))
                    .on_click(move |_| {
                        for v in &rows {
                            v.update(|n| *n = n.saturating_add(1));
                        }
                        tick.update(|t| *t = t.saturating_add(1));
                    }),
            )
            .children(
                values
                    .iter()
                    .enumerate()
                    .map(move |(i, v)| app_row(u32::try_from(i).unwrap_or(0), *v, tick)),
            )
    })
    .named("Dashboard")
    .into_element()
}

#[derive(Clone, Copy, Debug)]
enum Case {
    Idle,
    Scrolling,
    AppData,
}

/// The blocks a case's frames wrote, its times drawn from `model` (`None`: the host's real clock), its names already
/// in `windows`.
fn capture(case: Case, windows: &mut Windows, model: Option<scripted::Model>) -> Vec<Vec<u8>> {
    let _clock = model.map(scripted::Clock::start);
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    gui::profile::page("Measure");
    let mut blocks = Vec::new();
    match case {
        Case::Idle => {
            let mut s = Scenario::measuring(idle, 300, 420, 1.0).unwrap();
            s.settle().unwrap();
            drain(&mut feed, windows, &mut blocks);
            blocks.clear();
            for _ in 0..CAPTURED {
                s.frame("idle").unwrap();
                drain(&mut feed, windows, &mut blocks);
            }
        }
        Case::Scrolling => {
            let state = ListState::new(24.0);
            let mut s = Scenario::measuring(move || scroll(state), 300, 420, 1.0).unwrap();
            s.settle().unwrap();
            drain(&mut feed, windows, &mut blocks);
            blocks.clear();
            for i in 0..u64::from(CAPTURED) {
                s.act("scroll", || state.scroll_to_row(i.saturating_mul(3)));
                s.frame("scroll").unwrap();
                drain(&mut feed, windows, &mut blocks);
            }
        }
        Case::AppData => {
            let mut s = Scenario::measuring(app_data, 600, 900, 1.0).unwrap();
            s.settle().unwrap();
            drain(&mut feed, windows, &mut blocks);
            blocks.clear();
            let (x, y) = s.locate("refresh").unwrap();
            for _ in 0..CAPTURED {
                s.click(x, y);
                s.frame("refresh").unwrap();
                drain(&mut feed, windows, &mut blocks);
            }
        }
    }
    // A pool attached anew lets this one go.
    gui::profile::pool().0.attach();
    gui::profile::page_clear();
    assert_eq!(feed.dropped(), 0, "{case:?}: the pool kept every block");
    blocks
}

struct Minute {
    bytes: usize,
    logs: usize,
    frames: u64,
    sent: u64,
    unsent: u64,
    raw_block: usize,
    /// Every log as sent, in order.
    sent_logs: Vec<serde_json::Map<String, serde_json::Value>>,
}

/// A minute of `blocks` in turn at 120 Hz, through the collector, decorated as sent.
fn replay(windows: &mut Windows, blocks: &[Vec<u8>]) -> Minute {
    let (app, session) = (APP, SESSION);
    // The machine's facts are pinned at their widest plausible values (a date of this era, a 4 GiB resident set, a
    // day of CPU), so a log's size is the workload's and never under what a field session writes.
    let _machine = crate::pinned::pin(crate::pinned::Machine {
        date_ms: 1_797_000_000_000,
        resident_bytes: 4_294_967_296,
        cpu_us: 86_400_000_000,
    });
    let mut minute = Minute {
        bytes: 0,
        logs: 0,
        frames: 0,
        sent: 0,
        unsent: 0,
        raw_block: blocks
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            .checked_div(blocks.len())
            .unwrap_or(0),
        sent_logs: Vec::new(),
    };
    for i in 0..FRAMES {
        let mut b = blocks[usize::try_from(i).unwrap().checked_rem(blocks.len()).unwrap()].clone();
        b[8..16].copy_from_slice(&i.to_le_bytes());
        b[24..32].copy_from_slice(&i.saturating_mul(FRAME_NS).to_le_bytes());
        windows.block(&b, 0);
    }
    windows.close(Some(FRAMES.saturating_mul(FRAME_NS)), 0);
    let (closed, _) = windows.take();
    assert_eq!(
        u64::try_from(closed.len()).unwrap(),
        FRAMES.saturating_mul(FRAME_NS).div_ceil(WINDOW_NS),
        "six windows"
    );
    for mut window in closed {
        let head = &window.logs[0];
        minute.frames = minute.frames.saturating_add(head["frames"].as_u64().unwrap());
        minute.sent = minute.sent.saturating_add(head["frames_sent"].as_u64().unwrap());
        minute.unsent = minute.unsent.saturating_add(head["frames_unsent"].as_u64().unwrap());
        for log in std::mem::take(&mut window.logs) {
            let log = decorate(&app, session, log);
            minute.bytes = minute.bytes.saturating_add(encode::json_len(&log));
            minute.logs = minute.logs.saturating_add(1);
            minute.sent_logs.push(log);
        }
    }
    minute
}

/// D310 on the scripted model (D388, exact): every case sends all 7,200 frames of a busy 120 Hz minute within the
/// active minute's share. `FIELD_DELTA_REAL=1` runs the cases on the host's real clock instead and only prints them
/// (recorded in `docs/m10/measures.tsv` from a quiet machine, not gated: D114, D388).
#[test]
fn a_busy_120_hz_minute_stays_within_the_cap() {
    let real = std::env::var_os("FIELD_DELTA_REAL").is_some();
    let model = (!real).then_some(scripted::Model::CALIBRATED);
    let mut unsent = Vec::new();
    for case in [Case::Idle, Case::Scrolling, Case::AppData] {
        let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
        let mut windows = Windows::new(Arc::new(Counters::default()), decoration);
        let blocks = capture(case, &mut windows, model);
        assert!(
            blocks.len() >= usize::try_from(CAPTURED).unwrap(),
            "{case:?}: distinct capture"
        );
        if std::env::var_os("FIELD_DELTA_TIMING").is_some() {
            let chunks: Vec<Vec<&[u8]>> = blocks
                .chunks(600)
                .map(|b| b.iter().map(Vec::as_slice).collect())
                .collect();
            let mut encoder = encode::FrameEncoder::default();
            let mut best = u128::MAX;
            for _ in 0..5 {
                let start = std::time::Instant::now();
                for chunk in &chunks {
                    std::hint::black_box(encoder.frames_blob(chunk, 0, &[]));
                }
                best = best.min(start.elapsed().as_nanos());
            }
            println!(
                "FIELD-DELTA-ENCODE case={case:?} ns_per_frame={}",
                best.checked_div(u128::try_from(blocks.len()).unwrap()).unwrap()
            );
        }
        let m = replay(&mut windows, &blocks);
        println!(
            "FIELD-DELTA-MEASURE {case:?}: clock {} bytes_per_min {} logs {} frames {} sent {} unsent {} raw_block {}",
            if real { "real" } else { "scripted" },
            m.bytes,
            m.logs,
            m.frames,
            m.sent,
            m.unsent,
            m.raw_block
        );
        if real {
            continue;
        }
        assert!(
            m.bytes <= ACTIVE_MINUTE_BYTES,
            "{case:?}: {} bytes in a minute",
            m.bytes
        );
        assert_eq!(m.frames, FRAMES, "{case:?}");
        assert_eq!(
            m.sent.saturating_add(m.unsent),
            FRAMES,
            "{case:?}: every frame sent or counted"
        );
        if m.sent != FRAMES {
            unsent.push((case, m.sent, m.unsent));
        }
    }
    assert!(unsent.is_empty(), "every frame must be sent: {unsent:?}");
}

/// The record offsets (and attribution entry offsets, after `@`) where two captures differ.
fn differing(a: &[Vec<u8>], b: &[Vec<u8>]) -> Vec<String> {
    const HEADER: usize = encode::RECORD_BYTES + 8;
    let mut at = std::collections::BTreeSet::new();
    if a.len() != b.len() {
        at.insert(format!("blocks {} vs {}", a.len(), b.len()));
    }
    for (x, y) in a.iter().zip(b) {
        if x.len() != y.len() {
            at.insert("block length".to_owned());
        }
        // `t0_ns` (24..32) is the real start of work; the replay sets it to the 120 Hz grid.
        let t0 = 24..32;
        for (i, _) in x
            .iter()
            .zip(y)
            .enumerate()
            .filter(|(i, (p, q))| p != q && !t0.contains(i))
        {
            at.insert(
                i.checked_sub(HEADER)
                    .map_or_else(|| format!("{i}"), |e| format!("@{}", e.checked_rem(28).unwrap_or(0))),
            );
        }
    }
    at.into_iter().collect()
}

/// Issue 925: the measure is a function of its workload. A case captured twice (each on a fresh thread, as a run
/// is) writes the same blocks and sends the same bytes, so its verdict against D310 is not the machine's load.
#[test]
fn a_scripted_minute_sends_the_same_bytes_every_run() {
    fn run(case: Case) -> (Vec<Vec<u8>>, Minute) {
        std::thread::spawn(move || {
            let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
            let mut windows = Windows::new(Arc::new(Counters::default()), decoration);
            let blocks = capture(case, &mut windows, Some(scripted::Model::CALIBRATED));
            let minute = replay(&mut windows, &blocks);
            (blocks, minute)
        })
        .join()
        .unwrap()
    }
    let mut differ = Vec::new();
    for case in [Case::Idle, Case::Scrolling, Case::AppData] {
        let (a, a_minute) = run(case);
        let (b, b_minute) = run(case);
        if let Some(at) = runs_differ((&a, &a_minute), (&b, &b_minute)) {
            differ.push(format!("{case:?}: {at}"));
        }
    }
    assert!(differ.is_empty(), "the same blocks and bytes every run: {differ:#?}");
}

/// Where two runs of one case differ, or `None` when they sent the same.
fn runs_differ(a: (&[Vec<u8>], &Minute), b: (&[Vec<u8>], &Minute)) -> Option<String> {
    let (blocks, minute) = a;
    let (other_blocks, other) = b;
    let mut at = differing(blocks, other_blocks);
    // The judgement is every log as sent, complete (review F4); what follows only names where they differ.
    let same = minute.sent_logs == other.sent_logs && minute.bytes == other.bytes;
    if minute.sent_logs.len() != other.sent_logs.len() {
        at.push(format!("logs {} vs {}", minute.sent_logs.len(), other.sent_logs.len()));
    }
    for (i, (x, y)) in minute.sent_logs.iter().zip(&other.sent_logs).enumerate() {
        for (key, value) in x {
            if y.get(key) != Some(value) {
                let shown = if key == "blob" {
                    "(a blob)".to_owned()
                } else {
                    value.to_string()
                };
                at.push(format!("log {i} {key}: {shown}"));
            }
        }
    }
    (!same || !at.is_empty()).then(|| format!("bytes {} vs {}, at {at:?}", minute.bytes, other.bytes))
}

/// Review F4: the run-twice judgement compares every log as sent, so a run whose blob differs at one character (equal
/// length, equal blocks) is told apart.
#[test]
fn the_run_twice_judgement_catches_one_changed_character_of_a_blob() {
    let (blocks, minute) = std::thread::spawn(|| {
        let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
        let mut windows = Windows::new(Arc::new(Counters::default()), decoration);
        let blocks = capture(Case::Idle, &mut windows, Some(scripted::Model::CALIBRATED));
        let minute = replay(&mut windows, &blocks);
        (blocks, minute)
    })
    .join()
    .unwrap();
    assert_eq!(
        runs_differ((&blocks, &minute), (&blocks, &minute)),
        None,
        "a run is the same as itself"
    );
    let mut changed = Minute {
        sent_logs: minute.sent_logs.clone(),
        ..minute
    };
    let log = changed
        .sent_logs
        .iter_mut()
        .find(|log| log.get("blob").and_then(|v| v.as_str()).is_some())
        .expect("a log with a blob");
    let mut blob = log.get("blob").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
    let first = if blob.starts_with('0') { "1" } else { "0" };
    blob.replace_range(..1, first);
    log.insert("blob".to_owned(), serde_json::Value::String(blob));
    assert!(
        runs_differ((&blocks, &minute), (&blocks, &changed)).is_some(),
        "one character of a blob changed, same length, same blocks"
    );
}

/// D388, the loaded host bounded: on a full-entropy time model (far noisier than any host) the sender still never
/// sends past a window's share of the active minute. Every window sends its `window` log with its profile, every
/// frame a detector fired on or that missed a vblank is sent, and what is left out is counted. The frames sent are
/// read back by the independent referee decoder, never from the sender's own counts.
#[test]
fn a_full_entropy_minute_keeps_the_share_and_the_frames_of_interest() {
    let mut of_interest = 0_u32;
    for case in [Case::Scrolling, Case::AppData] {
        let (faults, interesting) = full_entropy_faults(case);
        assert!(faults.is_empty(), "{case:?}: {faults:#?}");
        of_interest = of_interest.saturating_add(interesting);
    }
    // A minute with no frame of interest would test nothing of D310's order (App Data's has none: review N6).
    assert!(of_interest > 0, "the minutes hold frames of interest");
}

/// Review N6 (class 11): the full-entropy referee catches a sender that leaves the detector frames out while its
/// counts still add up (every frame sent or counted unsent).
#[test]
fn the_full_entropy_referee_catches_a_sender_that_drops_detector_frames() {
    let broken = crate::window::broken::drop_detector_frames();
    let (faults, of_interest) = full_entropy_faults(Case::Scrolling);
    drop(broken);
    assert!(of_interest > 0, "the minute holds frames of interest");
    assert!(
        faults.iter().any(|f| f.contains("of interest was not sent")),
        "the dropped detector frames are named: {faults:#?}"
    );
    assert!(
        !faults.iter().any(|f| f.contains("sent or counted")),
        "the broken sender's counts add up, so only the referee's read tells: {faults:#?}"
    );
}

/// What a full-entropy minute of `case` breaks of D310 and D388 ([`a_full_entropy_minute_keeps_the_share_and_the_frames_of_interest`]),
/// judged from the logs as sent through the independent referee decoder.
/// Also the number of frames of interest the minute held.
fn full_entropy_faults(case: Case) -> (Vec<String>, u32) {
    let share = crate::volume::window_bytes();
    let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
    let mut windows = Windows::new(Arc::new(Counters::default()), decoration);
    let blocks = capture(case, &mut windows, Some(scripted::Model::FULL_ENTROPY));
    let m = replay(&mut windows, &blocks);
    println!(
        "FIELD-DELTA-MEASURE {case:?}: clock full-entropy bytes_per_min {} sent {} unsent {}",
        m.bytes, m.sent, m.unsent
    );
    let mut faults = Vec::new();
    if m.frames != FRAMES {
        faults.push(format!("frames {} of {FRAMES}", m.frames));
    }
    if m.sent.saturating_add(m.unsent) != FRAMES {
        faults.push(format!(
            "{} sent and {} unsent: not every frame sent or counted",
            m.sent, m.unsent
        ));
    }
    // Per window: its logs within its share, its window log and profile first.
    let mut sent = std::collections::BTreeSet::new();
    let mut window_logs = 0_u32;
    let mut at = 0usize;
    while at < m.sent_logs.len() {
        let head = &m.sent_logs[at];
        if head["kind"] != "window" {
            faults.push(format!("log {at} opens a window as {}", head["kind"]));
        }
        if !head["profile"].as_str().is_some_and(|p| !p.is_empty()) {
            faults.push(format!("log {at}: no profile"));
        }
        window_logs = window_logs.saturating_add(1);
        let next = at.saturating_add(1);
        let end = m.sent_logs[next..]
            .iter()
            .position(|l| l["kind"] == "window")
            .map_or(m.sent_logs.len(), |p| next.saturating_add(p));
        let bytes: usize = m.sent_logs[at..end].iter().map(encode::json_len).sum();
        if bytes > share {
            faults.push(format!("window {window_logs} sent {bytes} of a {share} share"));
        }
        let blobs: Vec<&str> = m.sent_logs[at..end]
            .iter()
            .filter(|l| l["kind"] == "frames")
            .filter_map(|l| l["blob"].as_str())
            .collect();
        for row in crate::testkit::decode_blobs(&blobs).unwrap().as_array().unwrap() {
            for block in row[0].as_array().unwrap() {
                sent.insert(u64::from_le_bytes(crate::testkit::read_hex(block.as_str().unwrap(), 8)));
            }
        }
        at = end;
    }
    if window_logs != 6 {
        faults.push(format!("{window_logs} windows, not six"));
    }
    if u64::try_from(sent.len()).unwrap() != m.sent {
        faults.push(format!(
            "the referee reads {} frames sent, the sender counted {}",
            sent.len(),
            m.sent
        ));
    }
    let mut of_interest = 0_u32;
    for i in 0..FRAMES {
        let b = &blocks[usize::try_from(i).unwrap().checked_rem(blocks.len()).unwrap()];
        let interesting = b[256..260] != [0; 4] || b[96..98] != [0; 2] || b[98] != 0;
        of_interest = of_interest.saturating_add(u32::from(interesting));
        if interesting && !sent.contains(&i) {
            faults.push(format!("frame {i} of interest was not sent"));
        }
    }
    (faults, of_interest)
}

#[test]
fn field_delta_pool_blobs_decode_alone() {
    let mut windows = Windows::new(Arc::new(Counters::default()), 300);
    let blocks = capture(Case::Scrolling, &mut windows, Some(scripted::Model::CALIBRATED));
    let mut expected = std::collections::BTreeMap::new();
    for (i, mut block) in blocks.into_iter().take(24).enumerate() {
        let id = u64::try_from(i + 1).unwrap();
        let at = u64::try_from(i / 8).unwrap() * WINDOW_NS + id * FRAME_NS;
        block[8..16].copy_from_slice(&id.to_le_bytes());
        block[24..32].copy_from_slice(&at.to_le_bytes());
        expected.insert(id, crate::testkit::hex(&block));
        windows.block(&block, 0);
    }
    windows.close(None, 0);
    let (closed, _) = windows.take();
    let mut logs: Vec<_> = closed
        .iter()
        .flat_map(|c| &c.logs)
        .filter(|log| log["kind"] == "frames" && log["frames"].as_u64().unwrap() > 0)
        .collect();
    assert!(logs.len() >= 3);
    // Permute whole logs and skip one in the second pass. The referee has no access to earlier blobs.
    logs.reverse();
    logs.rotate_left(1);
    for skipped in [None, Some(1usize)] {
        let input: Vec<_> = logs
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skipped)
            .map(|(_, log)| log["blob"].as_str().unwrap())
            .collect();
        let decoded = crate::testkit::decode_blobs(&input).unwrap();
        let mut observed = std::collections::BTreeSet::new();
        for row in decoded.as_array().unwrap() {
            let mut previous = 0u64;
            for block in row[0].as_array().unwrap() {
                let hex = block.as_str().unwrap();
                let id = u64::from_le_bytes(crate::testkit::read_hex(hex, 8));
                assert!(id > previous && observed.insert(id));
                assert_eq!(expected.get(&id).map(String::as_str), Some(hex), "pool block {id}");
                previous = id;
            }
        }
        let missing = skipped.map_or(0, |i| usize::try_from(logs[i]["frames"].as_u64().unwrap()).unwrap());
        assert_eq!(observed.len(), expected.len() - missing);
    }
}
