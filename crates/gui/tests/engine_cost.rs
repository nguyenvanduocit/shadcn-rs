//! ENGINE-COST measures (D219): where a frame's allocations go, by phase
//! (built, recorded, committed), for a structural append to a long `each`
//! (issue 249) and for steady frames still and animated (issues 73, 83).
//! Each prints one `ENGINE_COST-MEASURE` line per case for
//! `tools/score.py --measure`; run in release:
//! `cargo test -q --release --locked -p gui --test engine_cost -- --ignored --nocapture --test-threads=1`.

use gui::prelude::*;
use gui::{Scenario, ScenarioError, Signal, div};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// One refresh at 60 Hz: steady frames are a display's pace apart (D070).
const REFRESH: std::time::Duration = std::time::Duration::from_nanos(16_666_667);

/// A frame's allocations: (whole frame, built, recorded, committed).
fn split(r: &gui::inspect::FrameReport) -> (u64, u64, u64, u64) {
    let f = &r.footprint;
    let a = |h: Option<gui::heap::ThreadHeap>| h.map_or(0, |h| h.allocations);
    (a(f.thread), a(f.built), a(f.recorded), a(f.committed))
}

fn print(case: &str, bindings: u64, setups: u64, unmounts: u64, (t, b, r, c): (u64, u64, u64, u64)) {
    println!(
        "ENGINE_COST-MEASURE {case}: setups {setups} unmounts {unmounts} bindings {bindings} alloc {t} built_alloc {b} recorded_alloc {r} committed_alloc {c}"
    );
}

/// Issue 249: one row appended to an unstyled `each` of `n` rows.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn append_split() -> Result<(), ScenarioError> {
    for n in [16_u32, 1024, 4096] {
        let len = Signal::new(n);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(gui::component::each(
                        move || (0..len.get()).collect::<Vec<_>>(),
                        |i| *i,
                        |_| div().height(1.0),
                    ))
                    .into_element()
            },
            200,
            120,
            1.0,
        )?;
        s.settle()?;
        let before = gui::component::stats();
        s.act("append one row", || len.set(n.saturating_add(1)));
        let r = s.frame("append")?;
        let after = gui::component::stats();
        print(
            &format!("append n={n}"),
            r.bindings,
            after.setups.saturating_sub(before.setups),
            after.unmounts.saturating_sub(before.unmounts),
            split(&r),
        );
    }
    Ok(())
}

/// Issues 73 and 83: steady frames at display pace, of a still page and
/// of one with a looping animation (the spinner's): the worst of ten
/// after twenty warm ones, and their bindings (R6: none).
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn steady_split() -> Result<(), ScenarioError> {
    for spinning in [false, true] {
        let mut s = Scenario::measuring(
            move || {
                let d = div().width(16.0).height(16.0).background(gui::Color::BLACK);
                let d = if spinning {
                    d.animation(gui::Animation::spin())
                } else {
                    d
                };
                div().child(d).into_element()
            },
            200,
            120,
            1.0,
        )?;
        s.play_motion();
        for _ in 0..20 {
            s.wait(REFRESH);
            s.settle()?;
        }
        s.take_reports();
        let before = gui::component::stats();
        for _ in 0..10 {
            s.wait(REFRESH);
            s.settle()?;
        }
        let reports = s.take_reports();
        let after = gui::component::stats();
        let worst = reports.iter().map(split).max().unwrap_or_default();
        print(
            if spinning { "steady spinning" } else { "steady still" },
            reports.iter().map(|r| r.bindings).sum(),
            after.setups.saturating_sub(before.setups),
            after.unmounts.saturating_sub(before.unmounts),
            worst,
        );
    }
    Ok(())
}
