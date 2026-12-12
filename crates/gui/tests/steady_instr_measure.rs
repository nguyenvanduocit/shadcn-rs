//! STEADY_INSTR-MEASURE (STEADY-INSTR, D333, issue 909): where a steady frame's
//! instructions go, by phase, on a list scroller at 10, 1,000 and 100,000
//! rows, and on a page of the same nodes with no scroller.
//!
//! A steady frame is what `crates/shadcn/examples/docs/bench.rs`
//! `steady_round` runs: the page at rest, one display refresh after the last
//! frame, `wait` then `settle`. `total` is the whole process over those frames
//! with nothing marking them (the bench's own number, `instr`); the phases are
//! a second, marked run ([`gui::testing::phase`]), so they add up to `total`
//! plus the marks' own cost and what runs between frames (`outside`).
//! Per-frame work counters ride beside them: nodes laid out, chunks recorded,
//! transform entries the compositor resolved, and what the compositor holds.
//!
//! Run in release:
//! `cargo test -q --release --locked -p gui --features testing --test steady_instr_measure -- --ignored --nocapture --test-threads=1`
#![cfg(feature = "testing")]
#![expect(clippy::expect_used, reason = "a measurement fixture")]

use std::time::Duration;

use gui::focus::FocusHandle;
use gui::instructions::Instructions;
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::testing::phase;
use gui::{Color, Scenario, ScenarioError, div, text};

/// One display refresh at 60 Hz (bench.rs `REFRESH`).
const REFRESH: Duration = Duration::from_nanos(16_666_667);
/// Uncounted frames before a round (bench.rs `WARM_FRAMES`).
const WARM: u32 = 16;
/// Frames in a round.
const FRAMES: u32 = 40;
/// Rounds; the least instructions is the number (bench.rs `ROUNDS`).
const ROUNDS: usize = 3;

const ROW: f32 = 24.0;
const VIEW: f32 = 480.0;

/// A page of a header, a list scroller of `rows` rows and a footer: the
/// shape of a chat page (a thread between a header and a composer).
fn list_page(rows: u64, hover: bool, focus: bool) -> Result<Scenario, ScenarioError> {
    let list = ListState::new(ROW);
    let composer = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(pct(100.0))
                .background(Color::WHITE)
                .child(text("Messages").height(32.0))
                .child(
                    virtual_each(
                        &list,
                        move || rows,
                        |i| i,
                        |i| {
                            div()
                                .height(ROW)
                                .background(Color::WHITE)
                                .child(text(format!("row {}", i.index())))
                        },
                    )
                    .height(VIEW),
                )
                .child(div().height(32.0).track_focus(composer).child(text("Send")))
        },
        960,
        640,
        2.0,
    )?;
    s.settle()?;
    // Inside the list, the band both sides of the window held.
    s.act("scroll into the list", || list.scroll_to_row((rows / 2).min(500)));
    s.settle()?;
    if hover {
        s.hover(40.0, 100.0);
    }
    if focus {
        s.act("focus the composer", || composer.focus());
        s.settle()?;
    }
    s.rest(Duration::from_secs(2))?;
    s.take_reports();
    Ok(s)
}

/// `nodes` rows in a plain column, no scroller.
fn flat_page(nodes: usize, hover: bool, focus: bool) -> Result<Scenario, ScenarioError> {
    let composer = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(pct(100.0))
                .background(Color::WHITE)
                .children((0..nodes / 2).map(|i| {
                    div()
                        .height(1.0)
                        .background(Color::WHITE)
                        .child(text(format!("row {i}")))
                }))
                .child(div().height(32.0).track_focus(composer).child(text("Send")))
        },
        960,
        640,
        2.0,
    )?;
    s.settle()?;
    if hover {
        s.hover(40.0, 100.0);
    }
    if focus {
        s.act("focus the composer", || composer.focus());
        s.settle()?;
    }
    s.rest(Duration::from_secs(2))?;
    s.take_reports();
    Ok(s)
}

fn frames(s: &mut Scenario, n: u32) -> Result<(), ScenarioError> {
    for _ in 0..n {
        s.wait(REFRESH);
        s.settle()?;
    }
    Ok(())
}

/// [`FRAMES`] steady frames, each phase counting its own instructions: what
/// each ran per frame.
fn marked(s: &mut Scenario) -> Result<phase::Spent, ScenarioError> {
    phase::arm().expect("an instruction counter");
    frames(s, FRAMES)?;
    let mut spent = phase::take();
    for p in &mut spent.phases {
        p.instructions = p.instructions.checked_div(u64::from(FRAMES)).unwrap_or(0);
        p.marks = p.marks.checked_div(u64::from(FRAMES)).unwrap_or(0);
    }
    Ok(spent)
}

/// What a case did per steady frame.
struct Case {
    total: u64,
    phases: phase::Spent,
    nodes: usize,
    chunks_held: usize,
    recorded: usize,
    placements: u64,
    resolve_visits: u64,
    hits: usize,
    transforms: usize,
}

fn measure(case: &str, s: &mut Scenario) -> Result<Case, ScenarioError> {
    let mut total = u64::MAX;
    let mut counter = Instructions::start().expect("an instruction counter");
    for _ in 0..ROUNDS {
        frames(s, WARM)?;
        let before = counter.read().expect("a count");
        frames(s, FRAMES)?;
        let after = counter.read().expect("a count");
        total = total.min(after.saturating_sub(before).checked_div(u64::from(FRAMES)).unwrap_or(0));
    }
    // The marked round: the same frames, each phase counting itself.
    frames(s, WARM)?;
    s.take_reports();
    let visits = s.compositor().resolve_visits();
    let phases = marked(s)?;
    let resolve_visits = s
        .compositor()
        .resolve_visits()
        .saturating_sub(visits)
        .checked_div(u64::from(FRAMES))
        .unwrap_or(0);
    let reports = s.take_reports();
    let recorded = reports
        .iter()
        .map(|r| r.paint.recorded)
        .sum::<usize>()
        .checked_div(reports.len())
        .unwrap_or(0);
    let placements = reports
        .iter()
        .map(|r| r.layout.placements)
        .sum::<u64>()
        .checked_div(u64::try_from(reports.len()).expect("a frame count"))
        .unwrap_or(0);
    let last = reports.last().expect("a frame");
    let shown = s.presented();
    let out = Case {
        total,
        phases,
        nodes: last.footprint.nodes,
        chunks_held: last.footprint.chunks.count,
        recorded,
        placements,
        resolve_visits,
        hits: shown.hits.len(),
        transforms: shown.properties.transforms.len(),
    };
    let mut line = format!("STEADY_INSTR-MEASURE {case}: total {}", out.total);
    for p in &out.phases.phases {
        line.push_str(&format!(" {} {}", p.name, p.instructions));
    }
    line.push_str(&format!(
        " nodes {} chunks_held {} recorded {} placements {} resolve_visits {} hits {} transforms {} rehovers {} per_mark {}",
        out.nodes,
        out.chunks_held,
        out.recorded,
        out.placements,
        out.resolve_visits,
        out.hits,
        out.transforms,
        out.phases.marks_of("rehover"),
        out.phases.per_mark,
    ));
    println!("{line}");
    Ok(out)
}

#[test]
fn steady_list_hook_counts() -> Result<(), ScenarioError> {
    let mut s = list_page(1_000, true, false)?;
    frames(&mut s, WARM)?;
    s.take_reports();
    let before = gui::component::stats();
    phase::arm().expect("an instruction counter");
    frames(&mut s, 4)?;
    let spent = phase::take();
    let after = gui::component::stats();
    let reports = s.take_reports();
    assert!(reports.len() >= 4);
    let setups = after.setups.saturating_sub(before.setups);
    let unmounts = after.unmounts.saturating_sub(before.unmounts);
    let bindings = reports.iter().map(|r| r.bindings).sum::<u64>();
    let hover_at = spent.marks_of("hover_at");
    let list_measure = spent.marks_of("list_measure");
    let visits = spent.marks_of("scroll_handle");
    let takes = spent.marks_of("take_handle");
    let plans = spent.marks_of("list_take");
    println!(
        "STEADY_LIST_HOOK-MEASURE rest: setups {setups} unmounts {unmounts} bindings {bindings} hover_at {hover_at} list_measure {list_measure} handle_visits {visits} list_steps {plans} plan_visits {takes}"
    );
    assert_eq!((setups, unmounts, bindings), (0, 0, 0));
    assert_eq!(hover_at, 0, "resting pointer");
    assert_eq!(list_measure, 0, "settled list");
    assert_eq!((visits, plans, takes), (0, 0, 0));
    Ok(())
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn steady_instr_measure() -> Result<(), ScenarioError> {
    let mut cases = Vec::new();
    for rows in [10_u64, 1_000, 100_000] {
        let mut s = list_page(rows, false, false)?;
        cases.push(measure(&format!("list_{rows}"), &mut s)?);
    }
    let nodes = cases.first().map_or(0, |c| c.nodes);
    let mut flat = flat_page(nodes, false, false)?;
    measure("flat_same_nodes", &mut flat)?;
    // The pointer resting on the page: hover works out again each frame.
    let mut hovered = list_page(1_000, true, false)?;
    measure("list_1000_pointer", &mut hovered)?;
    // Focus on a node of the page (a composer): what a steady frame does
    // with it must not walk the page.
    let mut focused = list_page(1_000, false, true)?;
    measure("list_1000_focus", &mut focused)?;
    let mut focused = flat_page(nodes, false, true)?;
    measure("flat_same_nodes_focus", &mut focused)?;
    let mut focused = flat_page(nodes * 20, false, true)?;
    measure("flat_20x_nodes_focus", &mut focused)?;
    // No per-row work in a steady frame (AGENTS.md): what a frame costs
    // does not move with the rows. 10 rows realise fewer nodes than the
    // window holds (35 against 189), so a frame there costs less by its
    // nodes, not its rows: the gate compares the two lists that realise
    // the same window.
    let (small, large) = (cases.get(1).expect("1000 rows"), cases.last().expect("100000 rows"));
    assert_eq!(small.nodes, large.nodes, "the window realises the same nodes");
    let spread = small.total.abs_diff(large.total);
    assert!(
        spread.saturating_mul(100) <= small.total,
        "a steady frame costs {} instructions at 1,000 rows and {} at 100,000: it grows with rows",
        small.total,
        large.total
    );
    for c in &cases {
        assert_eq!(
            (c.recorded, c.placements, c.resolve_visits),
            (0, 0, 0),
            "a steady frame does work"
        );
    }
    Ok(())
}
