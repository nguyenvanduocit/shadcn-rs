//! FIELD-SEND-VOLUME (D310): the bytes a busy 120 Hz session sends per active minute.
//!
//! Each case draws its interaction in a scenario on this thread with a profile pool attached, and keeps the blocks
//! the engine wrote. A minute at 120 Hz is then replayed through the collector's [`Windows`] (7,200 frames, the
//! captured blocks in turn, their `t0_ns` rewritten to the 120 Hz grid), every log decorated as the worker sends it.
//! Per case it prints `FIELD-SEND-VOLUME` with the bytes of logs per active minute, the frames the minute held, sent
//! and left unsent, and asserts the minute within [`ACTIVE_MINUTE_BYTES`].

use std::sync::Arc;

use gui::prelude::*;
use gui::profile::Feed;
use gui::{Color, Element, ListState, Scenario, Signal, div, once, text};

use crate::encode;
use crate::volume::{ACTIVE_MINUTE_BYTES, WINDOW_NS};
use crate::window::Windows;
use crate::worker::{Counters, decorate};

/// Frames drawn per case before the replay: their blocks in turn span more than deflate's 32 KB window, so the
/// replay does not compress better than a minute of distinct frames would.
const CAPTURED: u32 = 120;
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
    for case in [Case::Idle, Case::Scrolling, Case::AppData] {
        let decoration = encode::json_len(&decorate(&APP, SESSION, serde_json::Map::new()));
        let mut windows = Windows::new(0, Arc::new(Counters::default()), decoration);
        let blocks = capture(case, &mut windows);
        let line = if blocks.is_empty() {
            // Frames with no cause write no record: an idle session sends no window at all.
            format!("FIELD-SEND-VOLUME case={case:?} bytes_per_min=0 logs=0 frames=0 sent=0 unsent=0 raw_block=0")
        } else {
            let m = replay(&mut windows, &blocks);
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
            format!(
                "FIELD-SEND-VOLUME case={case:?} bytes_per_min={} logs={} frames={} sent={} unsent={} raw_block={}",
                m.bytes, m.logs, m.frames, m.sent, m.unsent, m.raw_block
            )
        };
        println!("{line}");
    }
}
