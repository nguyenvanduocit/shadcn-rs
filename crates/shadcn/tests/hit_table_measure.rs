//! `HIT-MEASURE` (D334 T2, docs/research-2026-12-10-gpui-bounds-tree.md
//! section h): the hit table's work per frame and per pointer move, in
//! three scenarios: a resting pointer over a layout animation, a windowed
//! 1M-row list scrolled by the compositor and by the UI, and a scaled zoom
//! preview. Per case, over `steps` frames or moves:
//!
//! - `table_walks`: walks of the whole frame for the compositor's tables
//!   (paint's `begin_tables`);
//! - `index_builds`: hit indexes made (`HitIndex::build`, once a new table
//!   is first hit);
//! - `candidates`: index nodes and entries hits examined;
//! - `spaces_built`: spaces of a hit index packed (only those whose boxes'
//!   bounds changed, HIT-TABLE-INCREMENTAL);
//! - `placed`: spaces placed on the canvas (once a frame a hit first hits
//!   through);
//! - `endpoint_checks`: nodes a patch of the tables looked at for moving
//!   nodes' destination recordings (the nodes it visited, never every
//!   moving node).
//!
//! Each step the UI drives asserts that the UI committed, and each list
//! step that the screen shows the offset asked for.
//!
//! Each row counts one scope: a wheel's render-thread half (dispatch,
//! composition, presentation) apart from the UI's hover converging on
//! what it presented, and from the UI frame that takes the scroll in.
//!
//! A measure: it asserts only what the note says must already hold, that
//! a compositor scroll does no hit work once its gesture is latched, and
//! that it and a transform-only frame walk no table and build no index;
//! inside each such step, that the step did present the frame it claims.
//! The other counts are recorded for T3 (HIT-TABLE-INCREMENTAL).

use std::time::Duration;

use gui::component::once;
use gui::compositor::Dispatched;
use gui::inspect::{HitWork, hit_work};
use gui::list::{Columns, ListState, Width};
use gui::motion::{Extent, Keyframe, Pose};
use gui::prelude::*;
use gui::style::FlexDirection;
use gui::{Animation, Color, Easing, Scenario, ScenarioError, Signal, div};
use shadcn::{table_body_virtual, table_cell, table_row_on};

/// One display refresh.
const FRAME: Duration = Duration::from_nanos(16_666_667);
/// Frames or moves a case measures.
const STEPS: u32 = 10;

fn add(a: HitWork, b: HitWork) -> HitWork {
    HitWork {
        table_walks: a.table_walks.saturating_add(b.table_walks),
        index_builds: a.index_builds.saturating_add(b.index_builds),
        spaces_built: a.spaces_built.saturating_add(b.spaces_built),
        candidates: a.candidates.saturating_add(b.candidates),
        placed: a.placed.saturating_add(b.placed),
        endpoint_checks: a.endpoint_checks.saturating_add(b.endpoint_checks),
    }
}

/// The work of `steps` runs of `counted`, each after `before` (not
/// counted), printed as a `HIT-MEASURE` line.
fn measure(
    s: &mut Scenario,
    case: &str,
    mut before: impl FnMut(&mut Scenario, u32),
    mut counted: impl FnMut(&mut Scenario, u32) -> Result<(), ScenarioError>,
) -> Result<HitWork, ScenarioError> {
    let mut total = HitWork::default();
    for i in 0..STEPS {
        before(s, i);
        let at = hit_work();
        counted(s, i)?;
        total = add(total, hit_work().since(at));
    }
    print_line(case, total);
    Ok(total)
}

/// `total` over `STEPS` as a `HIT-MEASURE` line.
fn print_line(case: &str, total: HitWork) {
    print_steps(case, STEPS, total);
}

/// `total` over `steps` as a `HIT-MEASURE` line.
#[expect(clippy::print_stdout, reason = "score.py reads deterministic interaction counts")]
fn print_steps(case: &str, steps: u32, total: HitWork) {
    // The quiet test runner can leave a progress dot on the current line.
    println!(
        "\nHIT-MEASURE {case}: steps {steps} table_walks {} index_builds {} spaces_built {} candidates {} placed {} endpoint_checks {}",
        total.table_walks,
        total.index_builds,
        total.spaces_built,
        total.candidates,
        total.placed,
        total.endpoint_checks
    );
}

/// That a step the UI drives committed: the commit shown moved on.
fn ui_committed(case: &str, before: (u64, u64), after: (u64, u64)) {
    assert!(
        after.1 > before.1,
        "{case}: the UI committed nothing ({before:?} -> {after:?})"
    );
}

/// The vertical offset the screen shows the one scroll container that
/// scrolls (the list) at.
fn shown_offset(s: &Scenario) -> f32 {
    let p = s.presented();
    let offsets: Vec<f32> = p
        .scrollers
        .iter()
        .filter(|sc| sc.max.1 > 0.0)
        .map(|sc| sc.offset.1)
        .collect();
    assert_eq!(offsets.len(), 1, "one scroll container scrolls: {offsets:?}");
    offsets.first().copied().unwrap_or(f32::NAN)
}

/// The frame number and the commit of what the screen shows.
fn on_screen(s: &Scenario) -> (u64, u64) {
    let p = s.presented();
    (p.frame, p.commit)
}

/// That a step presented a new frame of the commit shown before it: a
/// compositor-only frame (the UI committed nothing).
fn compositor_only(case: &str, before: (u64, u64), after: (u64, u64)) {
    assert!(
        after.0 > before.0,
        "{case}: no frame presented ({before:?} -> {after:?})"
    );
    assert_eq!(after.1, before.1, "{case}: the UI committed ({before:?} -> {after:?})");
}

/// The render thread's half of one wheel turn of `dy` at the pointer:
/// dispatch, composition and presentation, asserted a compositor scroll
/// that presented a compositor-only frame. Its work.
fn compositor_wheel(s: &mut Scenario, case: &str, dy: f32) -> HitWork {
    let shown = on_screen(s);
    let at = hit_work();
    let dispatched = s.wheel_composited(dy);
    let work = hit_work().since(at);
    assert_eq!(dispatched, Dispatched::Scrolled, "{case}: the compositor scrolls");
    compositor_only(case, shown, on_screen(s));
    work
}

/// Wheel turns of `dy` at the pointer, the render thread's half and the
/// UI's apart:
/// - `{case} compositor route`: the gesture's first event, routed through
///   the frame shown (a hit), then latched;
/// - `{case} compositor`: `STEPS` events of the gesture after it, each
///   following the latch, from dispatch to presentation;
/// - `{case} compositor hover`: the UI's hover converging on each frame
///   those present (`Scenario::converge`, as an idle UI does).
///
/// The route and the compositor rows' works.
fn measure_wheel(s: &mut Scenario, case: &str, dy: f32) -> (HitWork, HitWork) {
    let route = compositor_wheel(s, case, dy);
    print_steps(&format!("{case} compositor route"), 1, route);
    s.converge();
    let (mut render, mut hover) = (HitWork::default(), HitWork::default());
    for _ in 0..STEPS {
        render = add(render, compositor_wheel(s, case, dy));
        let at = hit_work();
        s.converge();
        hover = add(hover, hit_work().since(at));
    }
    print_line(&format!("{case} compositor"), render);
    print_line(&format!("{case} compositor hover"), hover);
    (route, render)
}

/// One frame at display pace.
fn next_frame(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(FRAME);
    s.settle()
}

/// Forty boxes that take the pointer under a bar whose height loops from
/// 20 to 120 px: every frame lays them out at new places.
fn growing() -> gui::Element {
    let grow = Animation::new(
        vec![
            Keyframe::new(0.0, Pose::default().height(Some(Extent::Px(20.0)))),
            Keyframe::new(1.0, Pose::default().height(Some(Extent::Px(120.0)))),
        ],
        1.0,
        Easing::Linear,
    )
    .infinite();
    let mut page = div().flex_direction(FlexDirection::Column).child(
        div()
            .width(200.0)
            .height(20.0)
            .flex_shrink(0.0)
            .background(Color::BLACK)
            .animation(grow),
    );
    for _ in 0..40 {
        page = page.child(div().height(12.0).flex_shrink(0.0).on_click(|_| {}));
    }
    page.into_element()
}

/// (a) A resting pointer over a layout animation, and a pointer moving
/// over it.
#[test]
#[ignore = "score.py --measure"]
fn layout_animation_under_a_resting_pointer() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(growing, 240, 400, 1.0)?;
    s.play_motion();
    s.hover(60.0, 200.0);
    for _ in 0..3 {
        next_frame(&mut s)?;
    }
    let resting = measure(
        &mut s,
        "layout-anim resting",
        |_, _| {},
        |s, _| {
            let shown = on_screen(s);
            next_frame(s)?;
            ui_committed("layout-anim resting", shown, on_screen(s));
            Ok(())
        },
    )?;
    let moving = measure(
        &mut s,
        "layout-anim moving",
        |_, _| {},
        |s, i| {
            let shown = on_screen(s);
            s.hover(60.0, 200.0 + f32::from(u16::try_from(i).unwrap_or(0)) * 7.0);
            next_frame(s)?;
            ui_committed("layout-anim moving", shown, on_screen(s));
            Ok(())
        },
    )?;
    // HIT-TABLE-INCREMENTAL: only boxes move, so the tables are patched
    // where they moved (no walk). Every box moves each frame, all in the
    // one space they share, so that space, the whole index, is packed
    // again once a frame: the work is O(changed), here all of it.
    for (case, work) in [("resting", resting), ("moving", moving)] {
        assert_eq!(work.table_walks, 0, "layout-anim {case}: patched, not walked: {work:?}");
        assert!(
            work.spaces_built <= u64::from(STEPS),
            "layout-anim {case}: the one space packed at most once a frame: {work:?}"
        );
    }
    Ok(())
}

/// (b) A windowed list of a million rows, each taking the pointer,
/// scrolled by the compositor (the wheel) and by the UI (`scroll_to_row`).
#[test]
#[ignore = "score.py --measure"]
fn a_million_row_list_scrolled_by_the_compositor_and_the_ui() -> Result<(), ScenarioError> {
    const ROWS: u64 = 1_000_000;
    let list = ListState::new(32.0);
    let mut s = Scenario::measuring(
        move || {
            once::component(move || {
                let columns = Columns::new([Width::Fr(1.0)]);
                table_body_virtual(
                    &list,
                    || ROWS,
                    |i| i,
                    move |row| {
                        table_row_on(
                            &columns,
                            false,
                            [table_cell(format!("Row {}", row.key())).on_click(|_| {})],
                        )
                        .height(32.0)
                    },
                )
                .width(320.0)
                .height(256.0)
            })
            .into_element()
        },
        320,
        256,
        1.0,
    )?;
    s.settle()?;
    s.hover(100.0, 100.0);
    s.settle()?;
    // The compositor scrolls and draws without the UI; the UI's hover
    // that converges on what it presented, and the UI's frame that takes
    // the scroll in, are counted apart.
    let (route, wheel) = measure_wheel(&mut s, "list wheel", 4.0);
    s.settle()?;
    // Issue 957: the UI frame that takes the scroll in, the list's window
    // unchanged, changes one scroll container's entry and the scrollbar
    // thumb's hit (a node laid out by the scroll): patched, no walk, and
    // no index made from nothing.
    // Before each wheel: the offset and the commit shown.
    let was = std::cell::Cell::new((0.0_f32, (0, 0)));
    let wheel_ui = measure(
        &mut s,
        "list wheel ui",
        |s, _| {
            was.set((shown_offset(s), on_screen(s)));
            assert!(s.wheel(4.0), "list wheel ui: the compositor scrolls");
        },
        |s, _| {
            s.settle()?;
            let (offset, shown) = was.get();
            ui_committed("list wheel ui", shown, on_screen(s));
            assert_eq!(shown_offset(s), offset + 4.0, "list wheel ui: scrolled by the wheel");
            Ok(())
        },
    )?;
    let scroll_ui = measure(
        &mut s,
        "list scroll ui",
        |_, _| {},
        |s, i| {
            let shown = on_screen(s);
            let row = u64::from(i) + 1;
            s.act("one row", || list.scroll_to_row(row));
            s.settle()?;
            ui_committed("list scroll ui", shown, on_screen(s));
            assert_eq!(
                f64::from(shown_offset(s)),
                list.offset_of(row),
                "list scroll ui: row {row} at the top"
            );
            Ok(())
        },
    )?;
    for (case, work) in [("list wheel ui", wheel_ui), ("list scroll ui", scroll_ui)] {
        assert_eq!(
            (work.table_walks, work.index_builds),
            (0, 0),
            "{case}: the window unchanged, the tables are patched: {work:?}"
        );
        // The thumb's space alone, the rows' kept.
        assert!(
            work.spaces_built <= u64::from(STEPS),
            "{case}: one space packed a frame at most: {work:?}"
        );
    }
    // The window moves on by forty rows a step: rows come and go, an edit
    // of the frame's structure that paint's order-edit record walks (the
    // tables with it, one walk a frame); the index packs again only the
    // spaces whose boxes changed.
    measure(
        &mut s,
        "list window ui",
        |_, _| {},
        |s, i| {
            let shown = on_screen(s);
            let row = 100 + u64::from(i) * 40;
            s.act("forty rows", || list.scroll_to_row(row));
            s.settle()?;
            ui_committed("list window ui", shown, on_screen(s));
            assert_eq!(
                f64::from(shown_offset(s)),
                list.offset_of(row),
                "list window ui: row {row} at the top"
            );
            Ok(())
        },
    )?;
    measure(
        &mut s,
        "list moves",
        |_, _| {},
        |s, i| {
            s.hover(100.0, 20.0 + f32::from(u16::try_from(i).unwrap_or(0)) * 21.0);
            s.settle()
        },
    )?;
    assert_eq!(
        wheel,
        HitWork::default(),
        "a compositor scroll walks no table, builds no index, examines no candidate and places no space"
    );
    // Routing a gesture's first event is a hit in the frame shown: it
    // reads the index kept, and walks and builds nothing.
    assert_eq!(
        (route.table_walks, route.index_builds),
        (0, 0),
        "a wheel routed by the compositor walks no table and builds no index"
    );
    Ok(())
}

/// A 10x10 grid of boxes that take the pointer, in a preview scaled by
/// `zoom`, or by a looping zoom animation when `animated`.
fn preview(zoom: Signal<f32>, animated: bool) -> gui::Element {
    let mut grid = div().flex_direction(FlexDirection::Column).width(300.0).height(200.0);
    for _ in 0..10 {
        let mut line = div().flex_shrink(0.0).height(20.0);
        for _ in 0..10 {
            line = line.child(div().width(30.0).height(20.0).flex_shrink(0.0).on_click(|_| {}));
        }
        grid = grid.child(line);
    }
    let grid = if animated {
        grid.animation(
            Animation::new(
                vec![
                    Keyframe::new(0.0, Pose::default().scale(Some(0.5))),
                    Keyframe::new(1.0, Pose::default().scale(Some(1.0))),
                ],
                1.0,
                Easing::Linear,
            )
            .infinite(),
        )
    } else {
        grid.scale(move || zoom.get())
    };
    div().width(320.0).height(240.0).child(grid).into_element()
}

/// (c) A scaled zoom preview: zoomed by a signal (the UI's transform-only
/// frames) and by a looping animation, under a resting pointer, and a
/// pointer moving over it.
#[test]
#[ignore = "score.py --measure"]
fn a_scaled_zoom_preview() -> Result<(), ScenarioError> {
    let zoom = Signal::new(0.5_f32);
    let mut s = Scenario::measuring(move || preview(zoom, false), 320, 240, 1.0)?;
    s.settle()?;
    s.hover(150.0, 100.0);
    s.settle()?;
    let zoomed = measure(
        &mut s,
        "zoom signal",
        |_, _| {},
        |s, i| {
            let shown = on_screen(s);
            let to = 0.5 + f32::from(u16::try_from(i).unwrap_or(0) + 1) * 0.04;
            s.act("zoom", || zoom.set(to));
            s.settle()?;
            // A frame the UI commits with only a transform changed:
            // presented, one commit on, the grid at the new scale.
            let now = on_screen(s);
            assert!(
                now.0 > shown.0,
                "zoom signal: no frame presented ({shown:?} -> {now:?})"
            );
            assert_eq!(
                now.1,
                shown.1.saturating_add(1),
                "zoom signal: one commit ({shown:?} -> {now:?})"
            );
            assert!(
                s.last().walk().any(|n| (n.look.transform.scale - to).abs() < 1e-6),
                "zoom signal: the frame committed shows the grid at {to}"
            );
            Ok(())
        },
    )?;
    measure(
        &mut s,
        "zoom moves",
        |_, _| {},
        |s, i| {
            s.hover(100.0 + f32::from(u16::try_from(i).unwrap_or(0)) * 9.0, 100.0);
            s.settle()
        },
    )?;
    let mut a = Scenario::measuring(move || preview(zoom, true), 320, 240, 1.0)?;
    a.play_motion();
    a.hover(150.0, 100.0);
    for _ in 0..3 {
        next_frame(&mut a)?;
    }
    let animated = measure(
        &mut a,
        "zoom anim resting",
        |_, _| {},
        |s, _| {
            let shown = on_screen(s);
            next_frame(s)?;
            let now = on_screen(s);
            assert!(now.0 > shown.0, "zoom anim: no frame presented ({shown:?} -> {now:?})");
            // A tick is a UI frame that commits the sampled transform.
            ui_committed("zoom anim resting", shown, now);
            Ok(())
        },
    )?;
    assert_eq!(
        (zoomed.table_walks, zoomed.index_builds),
        (0, 0),
        "zoom signal: a transform-only frame walks no table and builds no index"
    );
    // Issue 956: a tick of a running motion changes one moving node's
    // entry (its sampled transform): patched, no walk, the hit table kept.
    assert_eq!(
        (animated.table_walks, animated.index_builds),
        (0, 0),
        "zoom anim: one moving entry patched, the hit table kept: {animated:?}"
    );
    Ok(())
}
