//! FIELD-SEND-VOLUME (D310): the bytes a busy 120 Hz session sends per active minute.
//!
//! Each case draws its interaction in a scenario on this thread with a profile pool attached, and keeps the blocks
//! the engine wrote. A minute at 120 Hz is then replayed through the collector's [`Windows`] (7,200 frames, the
//! captured blocks in turn, their `t0_ns` rewritten to the 120 Hz grid), every log decorated as the worker sends it.
//! Per case it prints `FIELD-DELTA-MEASURE` with the bytes of logs per active minute, the frames the minute held, sent
//! and left unsent, and asserts the minute within [`ACTIVE_MINUTE_BYTES`].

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

/// The blocks a case's frames wrote, its names already in `windows`.
fn capture(case: Case, windows: &mut Windows) -> Vec<Vec<u8>> {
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
}

/// A minute of `blocks` in turn at 120 Hz, through the collector, decorated as sent.
fn replay(windows: &mut Windows, blocks: &[Vec<u8>]) -> Minute {
    let (app, session) = (APP, SESSION);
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
    for window in closed {
        let head = &window.logs[0];
        minute.frames = minute.frames.saturating_add(head["frames"].as_u64().unwrap());
        minute.sent = minute.sent.saturating_add(head["frames_sent"].as_u64().unwrap());
        minute.unsent = minute.unsent.saturating_add(head["frames_unsent"].as_u64().unwrap());
        for log in window.logs {
            minute.bytes = minute
                .bytes
                .saturating_add(encode::json_len(&decorate(&app, session, log)));
            minute.logs = minute.logs.saturating_add(1);
        }
    }
    minute
}

#[test]
fn a_busy_120_hz_minute_stays_within_the_cap() {
    let mut unsent = Vec::new();
    for case in [Case::Idle, Case::Scrolling, Case::AppData] {
        let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
        let mut windows = Windows::new(0, Arc::new(Counters::default()), decoration);
        let blocks = capture(case, &mut windows);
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
            "FIELD-DELTA-MEASURE {case:?}: bytes_per_min {} logs {} frames {} sent {} unsent {} raw_block {}",
            m.bytes, m.logs, m.frames, m.sent, m.unsent, m.raw_block
        );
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

#[test]
fn field_delta_pool_blobs_decode_alone() {
    let mut windows = Windows::new(0, Arc::new(Counters::default()), 300);
    let blocks = capture(Case::Scrolling, &mut windows);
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
