//! The windowed list (`virtual_each`, `ListState`; ADR-0026 K4c, ADR-0014)
//! under random scrolls, jumps, resizes and data splices, with rows whose
//! heights differ from the estimate.
//!
//! "Correct" is the docs and the project's referee: every frame equals a
//! cold rebuild (`Scenario::check_cold`); `ListState::window` is "the rows
//! built (in view or prefetched)", so the rows shown are exactly the data's
//! rows of the window, in order, each showing its key and `ListRow::index`
//! ("its row of the data"); the rows built are laid out edge to edge and
//! cover the viewport unless the data ends first; `scroll_to_row` puts the
//! row's top at the viewport's "exactly once the rows around it are
//! measured (within the extent: the start and the end clamp it)";
//! `scroll_into_view` shows the row whole; `splice` keeps the anchor's row.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::expect_used,
    clippy::panic,
    clippy::as_conversions,
    reason = "a test harness: small numbers, and a scenario that cannot run is a failed test"
)]

mod common;

use ephyra::{Config, check, gens};
use gui::app::Scenario;
use gui::layout::Content;
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::{Signal, div, text_bound};

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Wheel(#[ephyra(gen = gens::int(-600i32..=600))] i32),
    Fraction(#[ephyra(gen = gens::int(0u8..=10))] u8),
    ToRow(#[ephyra(gen = gens::int(0usize..=200))] usize),
    IntoView(#[ephyra(gen = gens::int(0usize..=200))] usize),
    ToEnd,
    Resize(#[ephyra(gen = gens::int(60u32..=400))] u32),
    Insert(
        #[ephyra(gen = gens::int(0usize..=200))] usize,
        #[ephyra(gen = gens::int(1usize..=20))] usize,
    ),
    Remove(
        #[ephyra(gen = gens::int(0usize..=200))] usize,
        #[ephyra(gen = gens::int(1usize..=20))] usize,
    ),
}

const WIDTH: u32 = 240;

fn height(id: u64) -> f32 {
    16.0 + (id % 4) as f32 * 8.0
}

/// The rows shown: (text, top) in frame order.
fn shown(s: &Scenario) -> Vec<(String, f32)> {
    s.last()
        .nodes
        .iter()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } if content.starts_with('r') => {
                Some((content.to_string(), n.bounds(gui::inspect::OUTSIDE).y))
            }
            _ => None,
        })
        .collect()
}

fn viewport(s: &Scenario) -> (f32, f32) {
    let b = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("list"))
        .expect("the list")
        .bounds(gui::inspect::OUTSIDE);
    (b.y, b.y + b.height)
}

fn run_case(start: usize, ops: &[Op]) {
    let data: Signal<Vec<u64>> = Signal::new((0..start as u64).collect());
    let state = ListState::new(20.0);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &state,
                move || data.with(|d| d.len() as u64),
                move |i| data.with(|d| d.get(i as usize).copied().unwrap_or(u64::MAX)),
                |r| {
                    let key = r.key();
                    div()
                        .height(height(key))
                        .child(text_bound(move || format!("r{key} i{}", r.index())))
                },
            )
            .named("list")
            .size(pct(100.0))
            .into_element()
        },
        WIDTH,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("the first frame matches a cold build");
    let mut next_id = start as u64;
    for (step, op) in ops.iter().enumerate() {
        let len = data.with_untracked(Vec::len);
        let mut jumped: Option<(usize, bool)> = None;
        match *op {
            Op::Wheel(dy) => {
                s.hover(WIDTH as f32 / 2.0, 10.0);
                s.wheel(dy as f32);
            }
            Op::Fraction(f) => s.act("fraction", || state.scroll_to_fraction(f64::from(f) / 10.0)),
            Op::ToRow(r) if len > 0 => {
                let r = r % len;
                jumped = Some((r, false));
                s.act("to row", || state.scroll_to_row(r as u64));
            }
            Op::IntoView(r) if len > 0 => {
                let r = r % len;
                jumped = Some((r, true));
                s.act("into view", || state.scroll_into_view(r as u64));
            }
            Op::ToRow(_) | Op::IntoView(_) => {}
            Op::ToEnd => s.act("to end", || state.scroll_to_end()),
            Op::Resize(h) => s.resize(WIDTH, h).expect("a resize"),
            Op::Insert(at, n) => {
                let at = at.min(len);
                let ids: Vec<u64> = (next_id..next_id + n as u64).collect();
                next_id += n as u64;
                s.act("insert", || {
                    data.update(|d| {
                        d.splice(at..at, ids);
                    });
                    state.splice(at as u64, 0, n as u64);
                });
            }
            Op::Remove(at, n) => {
                let at = at.min(len);
                let n = n.min(len - at);
                s.act("remove", || {
                    data.update(|d| {
                        d.drain(at..at + n);
                    });
                    state.splice(at as u64, n as u64, 0);
                });
            }
        }
        s.settle()
            .unwrap_or_else(|e| panic!("step {step} {op:?}: does not match a cold rebuild: {e}"));
        let d = data.with_untracked(Clone::clone);
        let window = state.window();
        let rows = shown(&s);
        let (top, bottom) = viewport(&s);
        assert!(
            window.end <= d.len() as u64,
            "step {step} {op:?}: window {window:?} past {} rows",
            d.len()
        );
        let want: Vec<String> = (window.start..window.end)
            .map(|i| format!("r{} i{i}", d[i as usize]))
            .collect();
        let texts: Vec<&str> = rows.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts, want, "step {step} {op:?}: the rows built are the window's");
        // Edge to edge, covering the viewport unless the data ends.
        for (i, pair) in rows.windows(2).enumerate() {
            let id = d[window.start as usize + i];
            assert!(
                (pair[1].1 - pair[0].1 - height(id)).abs() < 0.5,
                "step {step} {op:?}: rows {} and {} are not edge to edge: {rows:?}",
                window.start as usize + i,
                window.start as usize + i + 1
            );
        }
        if !d.is_empty() {
            assert!(!rows.is_empty(), "step {step} {op:?}: {} rows, none built", d.len());
            assert!(
                rows[0].1 <= top + 0.5,
                "step {step} {op:?}: a gap above the first row built: {rows:?}"
            );
            let last = rows.len() - 1;
            let end = rows[last].1 + height(d[window.start as usize + last]);
            assert!(
                end >= bottom - 0.5 || window.end == d.len() as u64,
                "step {step} {op:?}: a gap below the last row built ({end} < {bottom})"
            );
        }
        if let Some((r, whole)) = jumped
            && let Some(i) = (r as u64)
                .checked_sub(window.start)
                .filter(|&i| i < window.end - window.start)
        {
            let row_top = rows[i as usize].1;
            let row_bottom = row_top + height(d[r]);
            if whole {
                assert!(
                    row_top >= top - 0.5 && (row_bottom <= bottom + 0.5 || row_bottom - row_top > bottom - top),
                    "step {step} {op:?}: row {r} at {row_top}..{row_bottom} not whole in {top}..{bottom}"
                );
            } else {
                // The end clamps it: the last row's bottom at the viewport's,
                // or every row shown from the top when they all fit.
                let at_end = window.end == d.len() as u64 && {
                    let l = rows.len() - 1;
                    let end = rows[l].1 + height(d[window.start as usize + l]);
                    (end - bottom).abs() < 0.5 || (window.start == 0 && (rows[0].1 - top).abs() < 0.5 && end <= bottom)
                };
                assert!(
                    (row_top - top).abs() < 0.5 || at_end,
                    "step {step} {op:?}: row {r}'s top at {row_top}, the viewport's at {top}"
                );
            }
        } else if let Some((r, _)) = jumped {
            panic!("step {step} {op:?}: row {r} asked for is not built (window {window:?})");
        }
    }
}

#[test]
fn the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild() {
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            let config = Config::default().name("virtual_list").tests(150);
            common::done(&check(
                &config,
                (gens::int(0usize..=120), gens::vec(ephyra::any::<Op>()).len(1..=12)),
                |(start, ops): (usize, Vec<Op>)| run_case(start, &ops),
            ));
        })
        .expect("a thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}
