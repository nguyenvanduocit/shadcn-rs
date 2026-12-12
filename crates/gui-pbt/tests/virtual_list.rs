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
    WheelWithinRow(#[ephyra(gen = gens::int(-4i8..=4))] i8),
    OuterPan(#[ephyra(gen = gens::int(0u8..=64))] u8),
    FirstImpulse(#[ephyra(gen = gens::int(-900i32..=900))] i32),
    FlingLate(bool),
    OpenAligned(#[ephyra(gen = gens::int(0u16..=300))] u16),
    Fraction(#[ephyra(gen = gens::int(0u8..=10))] u8),
    ToRow(#[ephyra(gen = gens::int(0usize..=200))] usize),
    IntoView(#[ephyra(gen = gens::int(0usize..=200))] usize),
    ToEnd,
    GrowTailAfterJump,
    ResizeDuringEndJump(#[ephyra(gen = gens::int(120u16..=180))] u16),
    Resize(#[ephyra(gen = gens::int(60u32..=400))] u32),
    ResizeWidth(#[ephyra(gen = gens::int(120u32..=400))] u32),
    Prefetch(#[ephyra(gen = gens::int(0u16..=400))] u16),
    GrowFirst,
    RemoveAnchor,
    SwapAnchor,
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

fn fling_late(s: &mut Scenario, width: u32, up: bool) {
    use gui::compositor::{WheelInput, WheelPhase};
    let seen = gui::compositor::Seen::Frame(s.presented().frame);
    let t0 = gui::clock::current_seconds();
    let c = s.compositor();
    c.set_flings(true);
    for (i, phase) in [
        WheelPhase::Began,
        WheelPhase::Changed,
        WheelPhase::Changed,
        WheelPhase::Ended,
    ]
    .into_iter()
    .enumerate()
    {
        let time = t0 + i as f32 * 0.016;
        c.wheel_input(WheelInput {
            point: (width as f32 / 2.0, 10.0),
            delta: (0.0, if up { -60.0 } else { 60.0 }),
            time: gui::clock::nanos_of(time),
            precise: true,
            phase,
            seen,
        });
        c.tick(time);
    }
    gui::clock::advance_to(std::time::Duration::from_secs_f32(t0 + 0.18));
    s.frame_granted(|s| s.compositor().tick(t0 + 0.18)).expect("late grant");
    s.wait(std::time::Duration::from_secs(2));
    s.compositor().tick(t0 + 2.0);
}

fn open_aligned(row: u16) {
    let row = 50_000 + u64::from(row);
    let state = ListState::new(24.0);
    let open = Signal::new(false);
    let anchor = gui::NodeRef::new();
    let part = gui::NodeRef::new();
    let mut s = Scenario::measuring(
        move || {
            div().child(
                div()
                    .position(Position::Absolute)
                    .top(126.0)
                    .left(40.0)
                    .size(24.0)
                    .node_ref(anchor)
                    .child(gui::component::show(
                        move || open.get(),
                        move || {
                            gui::deferred(
                                gui::Positioning::Over {
                                    part,
                                    anchor_part: anchor,
                                    direction: gui::Direction::Ltr,
                                    min_height: 48.0,
                                },
                                virtual_each(
                                    &state,
                                    || 1_000_000,
                                    |i| i,
                                    move |r| {
                                        div()
                                            .height(24.0)
                                            .node_ref((r.key() == row).then_some(part))
                                            .named(if r.key() == row { "aligned part" } else { "row" })
                                    },
                                )
                                .width(100.0)
                                .height(240.0),
                            )
                        },
                    )),
            )
        },
        WIDTH,
        300,
        1.0,
    )
    .expect("aligned scenario");
    s.check_cold(true);
    s.settle().expect("closed");
    s.act("open aligned on an interior row", || {
        state.scroll_to_row_centred(row);
        open.set(true);
    });
    s.settle().expect("aligned opening");
    let node = s
        .last()
        .walk()
        .find(|n| n.name == Some("aligned part"))
        .expect("aligned row");
    let part = gui::testing::window_bounds(s.last(), node);
    assert!((part.y + part.height / 2.0 - 138.0).abs() <= 1.0);
}

fn height(id: u64, grown: Option<u64>) -> f32 {
    20.3 + (id % 4) as f32 * 8.0 + if grown == Some(id) { 13.7 } else { 0.0 }
}

/// The rows shown: (text, top) in frame order.
fn shown(s: &Scenario) -> Vec<(String, f32, f32)> {
    s.last()
        .walk()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } if content.starts_with('r') => Some((
                content.to_string(),
                gui::testing::window_bounds(s.last(), n).y,
                n.space(gui::inspect::OUTSIDE).y,
            )),
            _ => None,
        })
        .collect()
}

fn viewport(s: &Scenario) -> (f32, f32) {
    let b = s
        .last()
        .walk()
        .find(|n| n.name == Some("list"))
        .expect("the list")
        .bounds(gui::inspect::OUTSIDE);
    (b.y, b.y + b.height)
}

fn scroll_snap(s: &Scenario) -> f32 {
    s.last()
        .walk()
        .filter(|n| n.name != Some("list outer scroller"))
        .find_map(|n| n.scroll(gui::inspect::OUTSIDE))
        .map_or(0.0, |scroll| scroll.offset.1 + scroll.applied.1)
}

fn grow_tail_after_jump(s: &mut Scenario, state: ListState, grown: Signal<Option<u64>>, last: u64) {
    s.act("jump to the end", || {
        grown.set(None);
        state.scroll_to_end();
    });
    s.settle().expect("initial jump to the end");
    s.act("jump while already at the end", || state.scroll_to_end());
    s.settle().expect("repeated jump to the end");

    let tail_label = format!("r{last} ");
    let logical_tail = |s: &Scenario| {
        let rows = shown(s);
        let (text, y, _) = rows.last().expect("last row in the window");
        assert!(text.starts_with(&tail_label));
        y - scroll_snap(s)
    };
    let before = logical_tail(s);
    s.act("grow the last row", || grown.set(Some(last)));
    s.settle().expect("tail growth");
    assert_eq!(
        logical_tail(s),
        before,
        "a one-shot jump keeps the viewport still on later growth"
    );
}

fn end_jump_fixture(follow: bool) -> (Scenario, ListState, Signal<(f32, f32)>, Signal<f32>) {
    let state = ListState::new(20.0);
    let viewport = Signal::new((200.0, 200.0));
    let tail = Signal::new(20.0);
    let mut scenario = Scenario::measuring(
        move || {
            div().size(pct(100.0)).child(
                virtual_each(
                    &state,
                    || 32,
                    |row| row,
                    move |row| {
                        div()
                            .height(move || if row.key() == 31 { tail.get() } else { 20.0 })
                            .named(if row.key() == 31 { "tail" } else { "row" })
                    },
                )
                .width(move || viewport.get().0)
                .height(move || viewport.get().1),
            )
        },
        220,
        220,
        1.0,
    )
    .expect("end jump scenario");
    scenario.settle().expect("initial viewport");
    scenario.act("jump to the initial end", || {
        state.follow_tail(follow);
        state.scroll_to_end();
    });
    scenario.settle().expect("initial end");
    (scenario, state, viewport, tail)
}

fn end_position(s: &mut Scenario, state: ListState) -> (f32, f64, bool) {
    let frame = s.last();
    let tail = frame.walk().find(|n| n.name == Some("tail")).expect("built tail");
    let bounds = gui::testing::window_bounds(frame, tail);
    let (offset, at_end) = s.read(|| (state.view_top(), state.is_at_end()));
    (bounds.y + bounds.height, offset, at_end)
}

fn resize_during_end_jump(height: f32, post_layout: bool, follow: bool) {
    let (mut s, state, viewport, tail) = end_jump_fixture(follow);
    s.check_cold(true);
    gui::watch(
        move || state.view().width,
        move |&width, _| {
            if post_layout {
                viewport.set((width, height));
            }
        },
    );
    s.act("repeat the end jump and shrink the viewport", || {
        state.scroll_to_end();
        if post_layout {
            viewport.set((210.0, 200.0));
        } else {
            viewport.set((200.0, height));
        }
    });
    s.frame("commit the end jump").expect("end jump frame");
    let offset = 640.0 - f64::from(height);
    assert_eq!(
        end_position(&mut s, state),
        (height, offset, true),
        "post_layout={post_layout}, follow={follow}"
    );
    if post_layout && !follow {
        s.act("grow the tail in the next frame", || tail.set(40.0));
        s.frame("commit the growth").expect("later growth frame");
        assert_eq!(end_position(&mut s, state), (height + 20.0, offset, false));
    }
}

/// Check a retained coordinate when no surviving pivot could require a rebase.
/// The model knows the actual advances. Reserve one maximum row height for
/// every new row that the plan could still have estimated.
fn stable_boxes(previous: &[(u64, f32)], current: &[(u64, f32)], grown: Option<u64>, op: &Op) {
    let mut advance = 0.0;
    let mut uncertain = 0.0;
    let mut candidates = Vec::new();
    for &(key, top) in current {
        if let Some(&(_, old)) = previous.iter().find(|&&(id, _)| id == key) {
            candidates.push((key, old, top, old - advance, uncertain));
        } else {
            uncertain += 64.0;
        }
        advance += (height(key, grown) * 64.0).round() / 64.0;
    }
    if candidates.is_empty()
        || candidates
            .iter()
            .any(|&(_, _, _, first, error)| first <= error || first + advance + uncertain > 131_072.0)
    {
        return;
    }
    let new_origin = current[0].1;
    assert!(
        candidates
            .iter()
            .any(|&(_, old, top, _, _)| old.to_bits() == top.to_bits()),
        "{op:?}: every retained coordinate moved without needing a rebase"
    );
    for &(key, old, top, first, _) in &candidates {
        if candidates.iter().all(|&(_, _, _, other, _)| other == first) {
            assert_eq!(
                top.to_bits(),
                old.to_bits(),
                "{op:?}: retained row {key} moved at {new_origin}"
            );
        }
    }
}

fn run_case(start: usize, ops: &[Op]) {
    let data: Signal<Vec<u64>> = Signal::new((0..start as u64).collect());
    let grown = Signal::new(None);
    let state = ListState::new(20.0);
    let outer = gui::ScrollHandle::new();
    let mut s = Scenario::measuring(
        move || {
            let list = virtual_each(
                &state,
                move || data.with(|d| d.len() as u64),
                move |i| data.with(|d| d.get(i as usize).copied().unwrap_or(u64::MAX)),
                move |r| {
                    let key = r.key();
                    div()
                        .height(move || height(key, grown.get()))
                        .child(text_bound(move || format!("r{key} i{}", r.index())))
                },
            )
            .named("list")
            .size(pct(100.0))
            .flex_shrink(0.0);
            div()
                .size(pct(100.0))
                .named("list outer scroller")
                .flex_direction(gui::style::FlexDirection::Column)
                .overflow_x(gui::style::Overflow::Scroll)
                .track_scroll(&outer)
                .child(list)
                .child(div().width(pct(150.0)).height(0.0))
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
    let (mut width, mut viewport_height) = (WIDTH, 200);
    for (step, op) in ops.iter().enumerate() {
        let len = data.with_untracked(Vec::len);
        let before = state.window();
        let previous = shown(&s);
        let previous_keys = data.with_untracked(|d| d[before.start as usize..before.end as usize].to_vec());
        let mut jumped: Option<(usize, bool)> = None;
        match *op {
            Op::Wheel(dy) => {
                s.hover(width as f32 / 2.0, 10.0);
                s.wheel(dy as f32);
            }
            Op::WheelWithinRow(dy) => {
                s.hover(width as f32 / 2.0, 10.0);
                s.wheel(f32::from(dy));
            }
            Op::OuterPan(x) => s.act("program pan of the outer scroller", || {
                outer.scroll_to((f32::from(x), 0.0))
            }),
            Op::FirstImpulse(dy) => {
                s.rest(std::time::Duration::from_secs(2)).expect("rest");
                s.hover(width as f32 / 2.0, 10.0);
                s.wheel(dy as f32);
            }
            Op::FlingLate(up) => fling_late(&mut s, width, up),
            Op::OpenAligned(row) => {
                // A new Scenario starts its own script at zero.
                let at = gui::clock::current_nanos().max(s.presented().present_at);
                open_aligned(row);
                s.at(at);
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
            Op::GrowTailAfterJump => {
                if let Some(last) = data.with_untracked(|d| d.last().copied()) {
                    grow_tail_after_jump(&mut s, state, grown, last);
                }
            }
            Op::ResizeDuringEndJump(height) => {
                let at = gui::clock::current_nanos().max(s.presented().present_at);
                resize_during_end_jump(f32::from(height), true, false);
                s.at(at);
            }
            Op::Resize(h) => {
                viewport_height = h;
                s.resize(width, h).expect("a resize");
            }
            Op::ResizeWidth(w) => {
                width = w;
                s.resize(w, viewport_height).expect("a width resize");
            }
            Op::Prefetch(px) => s.act("prefetch", || state.set_prefetch(f32::from(px))),
            Op::GrowFirst => {
                let first = state.window().start as usize;
                s.act("grow first built row", || {
                    grown.set(data.with(|d| d.get(first).copied()))
                });
            }
            Op::RemoveAnchor => {
                let at = state.anchor().row as usize;
                if at < len {
                    s.act("remove the anchor", || {
                        data.update(|d| {
                            d.remove(at);
                        });
                        state.splice(at as u64, 1, 0);
                    });
                }
            }
            Op::SwapAnchor => {
                let a = state.anchor().row as usize;
                let b = a + 1;
                if b < len {
                    s.act("swap the anchor and the following row", || {
                        data.update(|d| d.swap(a, b));
                        assert!(state.reorder(len as u64, |i| {
                            Some(if i == a as u64 {
                                b as u64
                            } else if i == b as u64 {
                                a as u64
                            } else {
                                i
                            })
                        }));
                    });
                }
            }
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
        let texts: Vec<&str> = rows.iter().map(|(t, _, _)| t.as_str()).collect();
        assert_eq!(texts, want, "step {step} {op:?}: the rows built are the window's");
        if window.start > 0
            && !matches!(
                op,
                Op::GrowFirst | Op::GrowTailAfterJump | Op::Resize(_) | Op::ResizeWidth(_)
            )
        {
            let old: Vec<_> = previous_keys.into_iter().zip(previous.iter().map(|r| r.2)).collect();
            let current: Vec<_> = d[window.start as usize..window.end as usize]
                .iter()
                .copied()
                .zip(rows.iter().map(|r| r.2))
                .collect();
            stable_boxes(&old, &current, grown.get_untracked(), op);
        }
        // Judge coverage and alignment in logical space. The presented
        // rows include the paint offset floored to a device pixel.
        let snap = scroll_snap(&s);
        assert!(
            snap.abs() < 1.0,
            "step {step} {op:?}: device snapping shifted by {snap}"
        );
        let measured_height = |id| height(id, grown.get_untracked());
        for (i, pair) in rows.windows(2).enumerate() {
            let id = d[window.start as usize + i];
            assert_eq!(
                pair[1].2 - pair[0].2,
                (measured_height(id) * 64.0).round() / 64.0,
                "step {step} {op:?}: adjacent rows disagree with the quantized prefix sum: {rows:?}",
            );
        }
        if !d.is_empty() {
            assert!(!rows.is_empty(), "step {step} {op:?}: {} rows, none built", d.len());
            assert!(
                rows[0].1 - snap <= top + 0.5,
                "step {step} {op:?}: a gap above the first row built: {rows:?}"
            );
            let last = rows.len() - 1;
            let end = rows[last].1 - snap + measured_height(d[window.start as usize + last]);
            let content_top = rows[0].2 - top;
            assert!(content_top >= 0.0);
            if window.start == 0 {
                assert_eq!(content_top, 0.0);
            }
            assert!(rows[last].2 - top + measured_height(d[window.start as usize + last]) <= 131_072.0);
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
            let row_top = rows[i as usize].1 - snap;
            let row_bottom = row_top + measured_height(d[r]);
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
                    let end = rows[l].1 - snap + measured_height(d[window.start as usize + l]);
                    (end - bottom).abs() <= 0.5
                        || (window.start == 0 && (rows[0].1 - snap - top).abs() <= 0.5 && end <= bottom)
                };
                assert!(
                    (row_top - top).abs() <= 0.5 || at_end,
                    "step {step} {op:?}: row {r}'s top at {row_top}, the viewport's at {top}"
                );
            }
        } else if let Some((r, _)) = jumped {
            panic!("step {step} {op:?}: row {r} asked for is not built (window {window:?})");
        }
    }
}

#[test]
fn million_row_rebases_keep_the_whole_upward_impulse() {
    let config = Config::default().name("virtual_list_band").tests(16);
    common::done(&check(
        &config,
        (
            gens::int(400_000u64..=600_000),
            gens::vec((gens::int(33_000u32..=70_000), gens::int(1u8..=8), ephyra::any::<bool>())).len(2..=4),
        ),
        |(start, impulses): (u64, Vec<(u32, u8, bool)>)| {
            let list = ListState::new(24.0);
            let mut s = Scenario::measuring(
                move || virtual_each(&list, || 1_000_000, |i| i, |_| div().height(24.0)),
                200,
                200,
                1.0,
            )
            .expect("scenario");
            s.check_cold(true);
            s.settle().expect("initial list");
            s.act("jump into the list", || list.scroll_to_row(start));
            s.settle().expect("interior band");
            s.hover(8.0, 8.0);
            let mut expected = s.read(|| list.view_top());
            for (distance, steps, settle_each) in impulses {
                let steps = u32::from(steps);
                for i in 0..steps {
                    let part = distance / steps + u32::from(i < distance % steps);
                    assert!(s.wheel(-(part as f32)));
                    expected -= f64::from(part);
                    if settle_each || i + 1 == steps {
                        s.settle().expect("advance through a band floor");
                        assert_eq!(s.read(|| list.view_top()), expected);
                    }
                }
            }
        },
    ));
}

#[test]
fn a_fractional_top_after_insert_stays_in_the_zero_prefetch_window() {
    run_case(8, &[Op::Prefetch(0), Op::ToRow(2), Op::Insert(0, 1)]);
}

#[test]
fn a_one_shot_end_jump_releases_before_growth() {
    run_case(32, &[Op::GrowTailAfterJump]);
}

#[test]
fn end_jump_with_resize_before_layout() {
    resize_during_end_jump(160.0, false, false);
}

#[test]
fn end_jump_with_resize_during_layout() {
    resize_during_end_jump(160.0, true, false);
}

#[test]
fn end_jump_with_resize_during_layout_while_following() {
    resize_during_end_jump(160.0, true, true);
}

#[test]
fn end_jump_then_wheel_away_and_back() {
    for follow in [false, true] {
        let (mut s, state, _, tail) = end_jump_fixture(follow);
        s.hover(8.0, 8.0);
        s.wheel(-80.0);
        s.settle().expect("wheel away");
        s.wheel(160.0);
        s.settle().expect("wheel back to the end");
        assert_eq!(end_position(&mut s, state), (200.0, 440.0, true));
        s.act("grow the tail", || tail.set(80.0));
        s.settle().expect("tail growth");
        let expected = if follow {
            (200.0, 500.0, true)
        } else {
            (260.0, 440.0, false)
        };
        assert_eq!(end_position(&mut s, state), expected, "follow={follow}");
        if follow {
            s.act("stop following and grow again", || {
                state.follow_tail(false);
                tail.set(100.0);
            });
            s.settle().expect("growth with follow disabled");
            assert_eq!(end_position(&mut s, state), (220.0, 500.0, false));
        }
    }
}

#[test]
fn end_jump_is_cancelled_by_a_wheel_before_commit() {
    let (mut s, state, _, _) = end_jump_fixture(false);
    s.hover(8.0, 8.0);
    s.act("repeat the end jump", || state.scroll_to_end());
    assert!(s.wheel(-80.0));
    s.settle().expect("wheel cancels the pending jump");
    assert_eq!(end_position(&mut s, state), (280.0, 360.0, false));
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
