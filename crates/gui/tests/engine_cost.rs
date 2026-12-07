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
        let (mut reports, mut own) = (Vec::new(), 0_u64);
        for _ in 0..10 {
            let (frames, spent) = steady_frame(&mut s)?;
            let committed: u64 = frames.iter().map(|r| split(r).3).sum();
            own = own.max(committed.saturating_sub(spent));
            reports.extend(frames);
        }
        let after = gui::component::stats();
        let worst = reports.iter().map(split).max().unwrap_or_default();
        let (t, b, r, c) = worst;
        println!(
            "ENGINE_COST-MEASURE {}: setups {} unmounts {} bindings {} alloc {t} built_alloc {b} recorded_alloc {r} committed_alloc {c} own_commit_alloc {own}",
            if spinning { "steady spinning" } else { "steady still" },
            after.setups.saturating_sub(before.setups),
            after.unmounts.saturating_sub(before.unmounts),
            reports.iter().map(|r| r.bindings).sum::<u64>(),
        );
    }
    Ok(())
}

/// One frame at display pace: its reports, and what wgpu allocated in it
/// (the driver's own, which the commit's count includes and the engine
/// does not choose).
fn steady_frame(s: &mut Scenario) -> Result<(Vec<gui::inspect::FrameReport>, u64), ScenarioError> {
    let wgpu = gui::gpu::wgpu_allocations();
    s.wait(REFRESH);
    s.settle()?;
    let spent = gui::gpu::wgpu_allocations().saturating_sub(wgpu);
    Ok((s.take_reports(), spent))
}

/// A page with a looping animation among text, rounded boxes and rows: a
/// spinner's frame moves a path, composes a transform and redraws its
/// damage every refresh.
fn animated_page(spinning: Signal<bool>, rows: Signal<u32>) -> gui::Element {
    animated_page_with_border(spinning, rows, 0.0)
}

fn animated_page_with_border(spinning: Signal<bool>, rows: Signal<u32>, border: f32) -> gui::Element {
    let spinner = gui::component::show(
        move || spinning.get(),
        move || {
            div()
                .width(16.0)
                .height(16.0)
                .radius(gui::Corners::all(4.0))
                .border(border)
                .border_color(gui::Color::WHITE)
                .background(gui::Color::BLACK)
                .animation(gui::Animation::spin())
        },
    );
    div()
        .child(spinner)
        .child(gui::component::each(
            move || (0..rows.get()).collect::<Vec<_>>(),
            |i| *i,
            |row| {
                let i = row.key();
                let shade = match i % 3 {
                    0 => 0x00f4_f4f5,
                    1 => 0x00dd_e4ff,
                    _ => 0x00ff_e4d6,
                };
                div()
                    .height(12.0)
                    .radius(gui::Corners::all(3.0))
                    .background(gui::Color::hex(shade))
                    .child(gui::element::text(format!("row {i}")))
            },
        ))
        .into_element()
}

/// Issues 73 and 83 (ENGINE-COMMIT): the commit of a steady animated frame
/// (compose, draw, submit) allocates nothing of its own once warm: the
/// scene, plan, passes, uploads and work lists are last frames' memory.
/// What wgpu allocates inside its own calls is the driver's and is
/// subtracted. Warm past the path cache's window (60 frames), whose map
/// grows while it fills. What is left is bounded, not per frame: the path
/// arenas' free lists double now and then while the turning shape's
/// ranges fragment them, up to the jobs the cache keeps (its window).
#[test]
fn a_steady_animated_frame_commits_nothing_of_its_own() {
    check_animated_commit(0.0);
}

#[test]
fn a_rotating_bordered_spinner_stays_within_the_steady_commit_budget() {
    check_animated_commit(2.0);
}

#[expect(clippy::expect_used, reason = "a scenario or frame error fails the allocation test")]
fn check_animated_commit(border: f32) {
    gui::testing::both_passes(|pass| {
        let (spinning, rows) = (Signal::new(true), Signal::new(24_u32));
        let mut s = Scenario::measuring(move || animated_page_with_border(spinning, rows, border), 240, 200, 1.0)
            .expect("a scenario");
        pass.scenario(&mut s);
        s.play_motion();
        for _ in 0..90 {
            steady_frame(&mut s).expect("a warm frame");
        }
        let (mut total, mut frames_owning) = (0_u64, Vec::new());
        for step in 0..300 {
            let (frames, spent) = steady_frame(&mut s).expect("a steady frame");
            assert!(!frames.is_empty(), "the spinner draws every refresh");
            let committed: u64 = frames.iter().map(|r| split(r).3).sum();
            let own = committed.saturating_sub(spent);
            total = total.saturating_add(own);
            if own > 0 {
                frames_owning.push((step, own));
            }
        }
        pass.measured(|| {
            println!("border {border}: {total} own allocations in 300 frames");
            assert!(
                total <= 8 && frames_owning.len() <= 4,
                "300 steady animated frames committed {total} allocations of their own: {frames_owning:?}"
            );
        });
    });
}

/// At the same outer bounds a wider ring covers more pixels. Read back
/// each frame while the spinner is turning and the previous path is warm.
#[test]
fn a_rotating_border_draws_its_changed_width() -> Result<(), ScenarioError> {
    let width = Signal::new(2.0);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(48.0)
                        .radius(gui::Corners::all(8.0))
                        .background(gui::Color::BLACK)
                        .border(move || width.get())
                        .border_color(gui::Color::hex(0xff0000))
                        .animation(gui::Animation::spin()),
                )
                .into_element()
        },
        80,
        80,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    let mut red_area = |w| -> Result<usize, ScenarioError> {
        s.act("set border width", || width.set(w));
        steady_frame(&mut s)?;
        Ok(s.shot(false)?
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| matches!(p, [200..=255, 0..=32, 0..=32, _]))
            .count())
    };
    let thin = red_area(2.0)?;
    let thick = red_area(8.0)?;
    assert!(
        thin > 0 && thick > thin.saturating_mul(2),
        "red pixels: thin {thin}, thick {thick}"
    );
    Ok(())
}

/// A still page commits nothing at all: no frame drawn, nothing uploaded.
#[test]
fn a_still_frame_commits_nothing() {
    gui::testing::both_passes(|pass| {
        let (spinning, rows) = (Signal::new(false), Signal::new(24_u32));
        let mut s = Scenario::measuring(move || animated_page(spinning, rows), 240, 200, 1.0).expect("a scenario");
        pass.scenario(&mut s);
        s.play_motion();
        // Warm: the timeline's quarter second of frames kept for late input
        // filled, and the frames it lets go coming round to be reused.
        for _ in 0..40 {
            steady_frame(&mut s).expect("a warm frame");
        }
        for step in 0..5 {
            let (frames, _) = steady_frame(&mut s).expect("a steady frame");
            let committed: u64 = frames.iter().map(|r| split(r).3).sum();
            pass.measured(|| assert_eq!(committed, 0, "still frame {step} committed {committed}"));
        }
    });
}

/// Issue 249 (ENGINE-COMMIT): appending one row to a long `each` records
/// and commits a count that does not grow with the rows: the recorder's
/// subtree ends, chunk lists, tables and property trees are last frames'
/// memory, written in place. Row counts off the powers of two, so no
/// buffer doubles in the append itself.
#[test]
fn an_append_records_and_commits_a_count_independent_of_the_rows() {
    gui::testing::both_passes(|pass| {
        let counts: Vec<(u64, u64)> = [100_u32, 700, 3000]
            .into_iter()
            .map(|n| {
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
                )
                .expect("a scenario");
                pass.scenario(&mut s);
                s.settle().expect("settled");
                s.act("append one row", || len.set(n.saturating_add(1)));
                let (_, _, recorded, committed) = split(&s.frame("append").expect("a frame"));
                (recorded, committed)
            })
            .collect();
        pass.measured(|| {
            assert!(
                counts.windows(2).all(|w| matches!(w, [a, b] if a == b)),
                "(recorded, committed) by rows 100, 700, 3000: {counts:?}"
            );
        });
    });
}

/// ENGINE-COMMIT, failure class 28 (a reused buffer shows a previous
/// frame's entry): a page animated, then edited structurally (rows added
/// and removed, the spinner taken away and back, rows replaced), ends in
/// the pixels of the same page built fresh in that state, by a renderer
/// that never drew another frame. The cold pass also checks every frame
/// against a cold rebuild. Debug builds: the canvas check is theirs.
#[test]
#[cfg(debug_assertions)]
fn reused_frame_buffers_never_show_a_previous_frames_entry() {
    gui::testing::both_passes(|pass| {
        let (spinning, rows) = (Signal::new(true), Signal::new(30_u32));
        let mut s = Scenario::measuring(move || animated_page(spinning, rows), 240, 200, 1.0).expect("a scenario");
        pass.scenario(&mut s);
        s.play_motion();
        let steps: [(&str, Option<bool>, Option<u32>); 6] = [
            ("fewer rows", None, Some(7)),
            ("more rows", None, Some(19)),
            ("spinner gone", Some(false), None),
            ("spinner back", Some(true), Some(3)),
            ("rows again", None, Some(12)),
            ("spinner gone again", Some(false), Some(9)),
        ];
        for (step, (name, spin, n)) in (0_u64..).zip(steps) {
            // Each tick, the retained canvas (drawn from reused buffers,
            // damage only) against the frame painted whole aside.
            let mut check = gui::testing::MotionCheck::new("engine-commit", name, step);
            let start = gui::clock::current_nanos();
            for tick in 1..=4_u64 {
                s.check_motion_tick(&mut check, start.saturating_add(tick.saturating_mul(16_666_667)))
                    .expect("the retained canvas shows the frame painted whole");
            }
            s.act(name, || {
                if let Some(v) = spin {
                    spinning.set(v);
                }
                if let Some(v) = n {
                    rows.set(v);
                }
            });
            s.settle().expect("settled");
        }
        steady_frame(&mut s).expect("a frame at rest");
        let live = s.shot(false).expect("the live frame");
        let (fresh_spin, fresh_rows) = (Signal::new(false), Signal::new(9_u32));
        let mut fresh = Scenario::measuring(move || animated_page(fresh_spin, fresh_rows), 240, 200, 1.0)
            .expect("a fresh scenario");
        fresh.settle().expect("settled");
        let cold = fresh.shot(false).expect("the fresh frame");
        assert!(
            live.data() == cold.data(),
            "the edited page's pixels differ from the same page built fresh"
        );
    });
}
