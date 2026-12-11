//! PLOT-MARKS (issue 214): a mounted plot's mark geometry follows tracked values in place; draw and hit testing agree with a cold plot.

use gui::chunk::plot::{area, bars, line, plot, series};
use gui::prelude::*;
use gui::reactive::Signal;
use gui::{Color, Scenario};

#[derive(Clone, Copy)]
enum BarCase {
    Adjacent,
    Floor,
    AlignedFloor,
    Corners,
    BottomCorners,
}

// Only opaque palette pixels decide ownership. A mixed antialiased pixel
// has contributions from two marks, so it cannot identify one uniquely.
fn check_bar_pixels(case: BarCase) -> Result<(), gui::ScenarioError> {
    let data = series();
    let floor = series();
    floor.push(1, 0.5);
    let red = Color::hex(0xff0000);
    let hit = Signal::new(None);
    let (end, probe) = match case {
        BarCase::Adjacent => {
            data.append(&[1, 3], &[0.2, 0.8]);
            (4, (60, 30))
        }
        BarCase::Floor | BarCase::AlignedFloor => {
            data.append(&[1, 3], &[0.8, 0.8]);
            if matches!(case, BarCase::AlignedFloor) {
                floor.push(3, 0.5);
            }
            (4, (25, 75))
        }
        BarCase::Corners => {
            data.push(1, 0.8);
            (2, (31, 21))
        }
        BarCase::BottomCorners => {
            data.push(1, 0.2);
            (2, (31, 78))
        }
    };
    let mut scene = Scenario::measuring(
        move || {
            let p = plot()
                .x(0, end)
                .y(0.0, 1.0)
                .base(if matches!(case, BarCase::BottomCorners) {
                    1.0
                } else {
                    0.0
                });
            let p = match case {
                BarCase::Adjacent => p.mark(bars(data).width(50.0).color(red)),
                BarCase::Floor | BarCase::AlignedFloor => p
                    .mark(bars(data).width(20.0))
                    .mark(bars(data).width(20.0).color(red).on(floor)),
                BarCase::Corners | BarCase::BottomCorners => p
                    .mark(bars(data).width(40.0))
                    .mark(bars(data).width(40.0).radius(20.0).color(red)),
            };
            p.on_hover(move |h| hit.set(h)).build().size(100.0).into_element()
        },
        100,
        100,
        1.0,
    )?;
    scene.settle()?;
    let pixels = scene.shot(false)?;
    let mut seed = 481_u32;
    for i in 0..180 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let [a, b, ..] = seed.to_le_bytes();
        let (x, y): (u8, u8) = if i == 0 { probe } else { (a % 100, b % 100) };
        let expected = match pixels.pixel(u32::from(x), u32::from(y)) {
            Some([255, 255, 255, 255]) => None,
            Some([0, 0, 0, 255]) => Some(0),
            Some([255, 0, 0, 255]) => Some(usize::from(!matches!(case, BarCase::Adjacent))),
            _ => continue,
        };
        scene.hover(f32::from(x) + 0.5, f32::from(y) + 0.5);
        let actual = hit.get();
        assert_eq!(actual.map(|h| h.mark), expected, "pixel ({x},{y})");
        if matches!(case, BarCase::Adjacent) && expected.is_some() {
            assert_eq!(actual.map(|h| h.index), Some(u32::from(x >= 50)), "row at ({x},{y})");
        }
    }
    Ok(())
}

#[test]
fn adjacent_pixel_owner() -> Result<(), gui::ScenarioError> {
    check_bar_pixels(BarCase::Adjacent)
}
#[test]
fn uneven_floor_pixel_owner() -> Result<(), gui::ScenarioError> {
    check_bar_pixels(BarCase::Floor)?;
    check_bar_pixels(BarCase::AlignedFloor)
}
#[test]
fn rounded_pixel_owner() -> Result<(), gui::ScenarioError> {
    check_bar_pixels(BarCase::Corners)?;
    check_bar_pixels(BarCase::BottomCorners)
}

#[test]
fn seeded_edge_intent_pixels() -> Result<(), gui::ScenarioError> {
    let s = series();
    s.append(&[0, 2], &[0.8, 0.8]);
    let middle = series();
    middle.push(1, 0.8);
    let mut seed = 613_u32;
    for step in 0..12 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let width = 3.0 + f32::from(seed.to_le_bytes()[1] % 5);
        let color_first = step != 0 && seed & 8 != 0;
        let choose_area = step == 0 || seed & 2 != 0;
        let choose_bar = step != 0 && step % 3 == 0;
        let red = Color::hex(0xff0000);
        let make = |fixed: bool| {
            Scenario::measuring(
                move || {
                    let m = if choose_bar {
                        bars(middle)
                    } else if choose_area {
                        area(s)
                    } else {
                        line(s)
                    };
                    let ink = |m: gui::chunk::plot::Mark| {
                        if fixed || seed & 4 != 0 {
                            m.color(red)
                        } else {
                            m.color(move || red)
                        }
                    };
                    let size = |m: gui::chunk::plot::Mark| {
                        if fixed || (step != 0 && seed & 1 != 0) {
                            m.width(width)
                        } else {
                            m.width(move || width)
                        }
                    };
                    let m = if color_first { size(ink(m)) } else { ink(size(m)) };
                    // Issue 362: corner setters mixed as values and readers;
                    // the last one wins, and a line or area has no corners.
                    let r = f32::from(seed.to_le_bytes()[3] % 6);
                    let named = gui::Corners {
                        top_left: r,
                        top_right: 0.0,
                        bottom_right: r + 1.0,
                        bottom_left: 2.0,
                    };
                    let by_name = seed & 16 != 0;
                    let m = match (choose_bar, fixed) {
                        (false, true) => m,
                        (false, false) => m.radius(9.0).corners(move || gui::Corners::all(9.0)),
                        (true, true) if by_name => m.corners(named),
                        (true, true) => m.radius(r),
                        (true, false) => {
                            let m = if by_name {
                                m.radius(move || 9.0)
                            } else {
                                m.corners(gui::Corners::all(9.0))
                            };
                            match (by_name, seed & 32 != 0) {
                                (true, true) => m.corners(move || named),
                                (true, false) => m.corners(named),
                                (false, true) => m.radius(move || r),
                                (false, false) => m.radius(r),
                            }
                        }
                    };
                    plot().x(0, 2).y(0.0, 1.0).mark(m).build().size(100.0).into_element()
                },
                100,
                100,
                1.0,
            )
        };
        let mut live = make(false)?;
        live.settle()?;
        let image = live.shot(false)?;
        let mut cold = make(true)?;
        cold.settle()?;
        let fixed = cold.shot(false)?;
        for y in [20, 60] {
            assert_eq!(image.pixel(50, y), fixed.pixel(50, y), "step {step} at y {y}");
        }
        assert_eq!(image.data(), fixed.data());
        let y = if choose_bar { 60 } else { 20 };
        assert_eq!(
            image.pixel(50, y),
            Some(if !choose_bar && choose_area && color_first {
                [0, 0, 0, 255]
            } else {
                [255, 0, 0, 255]
            })
        );
    }
    Ok(())
}

// Each edit is checked against a fresh, fixed description, then against
// actual bar pixels and their independently calculated row and group.
#[test]
fn seeded_mounted_groups_follow_the_slot_and_rows() -> Result<(), gui::ScenarioError> {
    let slot = Signal::new(120.0_f32);
    let rows = Signal::new(2_u16);
    let points = series();
    points.append(&[1, 3], &[0.8, 0.8]);
    let hit = Signal::new(None);
    let fresh_hit = Signal::new(None);
    let make = |live: bool, size: f32, n: u16| {
        let hit = if live { hit } else { fresh_hit };
        let points = if live {
            points
        } else {
            let fresh = series();
            for row in 0..n {
                fresh.push(2 * i64::from(row) + 1, 0.8);
            }
            fresh
        };
        Scenario::measuring(
            move || {
                let view = plot().y(0.0, 1.0).base(0.0);
                let mut view = if live {
                    view.x_with(move || (0, 2 * i64::from(rows.get())))
                } else {
                    view.x(0, 2 * i64::from(n))
                };
                for side in [false, true] {
                    let mark = bars(points).color(if side { Color::BLACK } else { Color::hex(0xff0000) });
                    let mark = if live {
                        mark.width(move || slot.get() / (4.0 * f32::from(rows.get())))
                            .offset(move || {
                                if side {
                                    0.0
                                } else {
                                    -slot.get() / (4.0 * f32::from(rows.get()))
                                }
                            })
                    } else {
                        let w = size / f32::from(n) / 4.0;
                        mark.width(w).offset(if side { 0.0 } else { -w })
                    };
                    view = view.mark(mark);
                }
                let el = view.on_hover(move |h| hit.set(h)).build().height(80.0);
                gui::div()
                    .size(pct(100.0))
                    .child(if live {
                        el.width(move || slot.get())
                    } else {
                        el.width(size)
                    })
                    .into_element()
            },
            256,
            80,
            1.0,
        )
    };
    let mut mounted = make(true, 120.0, 2)?;
    mounted.settle()?;
    let ids = |s: &Scenario| s.last().walk().map(|n| n.id).collect::<Vec<_>>();
    let original = ids(&mounted);
    let mut seed = 615_u32;
    let mut resting = 30.5;
    mounted.hover(resting, 32.0);
    for step in 0..9 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        // Input stamped under A can arrive after B has committed. The real
        // move must recover A's picture and anchor, then converge back to B.
        let lagged = (step % 3 == 1).then(|| {
            (
                mounted.queue(gui::window::Input::PointerMoved { x: resting, y: 32. }),
                hit.get(),
            )
        });
        if step % 3 == 1 {
            points.push(2 * i64::from(rows.get()) + 1, 0.8);
            rows.set(rows.get() + 1);
        } else {
            slot.set(128.0 + f32::from(seed.to_le_bytes()[2] / 2));
        }
        mounted.frame("first frame with changed marks")?;
        let stationary = hit.get();
        if let Some((event, before)) = lagged {
            mounted.handle(event);
            assert_eq!(hit.get(), before, "lagging presentation at step {step}");
            mounted.frame("new presentation after queued move")?;
            assert_eq!(hit.get(), stationary);
        }
        assert_eq!(ids(&mounted), original);
        let picture = mounted.shot(false)?;
        let n = rows.get();
        let size = slot.get();
        fresh_hit.set(None);
        let mut cold = make(false, size, n)?;
        cold.settle()?;
        cold.hover(resting, 32.0);
        assert_eq!(stationary, fresh_hit.get(), "stationary pointer at step {step}");
        #[expect(clippy::as_conversions, reason = "interior device pixel")]
        let pixel = picture.pixel(resting as u32, 32);
        match pixel {
            Some([255, 0, 0, 255]) => assert_eq!(stationary.map(|h| h.mark), Some(0)),
            Some([0, 0, 0, 255]) => assert_eq!(stationary.map(|h| h.mark), Some(1)),
            Some([255, 255, 255, 255]) => assert_eq!(stationary, None),
            _ => {}
        }
        assert_eq!(picture.data(), cold.shot(false)?.data());
        let band = size / f32::from(n);
        for side in [false, true] {
            let row = if step % 3 == 1 {
                n - 1
            } else {
                u16::from(seed.to_le_bytes()[1]) % n
            };
            let x = (f32::from(row) + 0.5 + if side { 0.125 } else { -0.125 }) * band;
            #[expect(
                clippy::as_conversions,
                reason = "sample the device pixel containing the interior probe"
            )]
            let pixel = picture.pixel(x as u32, 32);
            assert_eq!(pixel, Some(if side { [0, 0, 0, 255] } else { [255, 0, 0, 255] }));
            mounted.hover(x, 32.0);
            cold.hover(x, 32.0);
            let live = hit.get();
            assert_eq!(live, fresh_hit.get());
            assert_eq!(
                live.map(|h| (h.mark, h.index)),
                Some((usize::from(side), u32::from(row)))
            );
            assert!(live.is_some_and(|h| (h.at.0 - x).abs() < 0.001));
            resting = x;
        }
        mounted.settle()?;
        assert_eq!(mounted.frame("steady")?.paint.recorded, 0);
    }
    Ok(())
}

#[test]
fn pointer_between_write_and_paint_uses_the_mounted_snapshot() -> Result<(), gui::ScenarioError> {
    let width = Signal::new(10.0);
    let hit = Signal::new(None);
    let points = series();
    points.push(1, 1.0);
    let mut scene = Scenario::measuring(
        move || {
            plot()
                .x(0, 4)
                .y(0.0, 2.0)
                .mark(
                    bars(points)
                        .offset(|| -> f32 { unreachable!("width replaces the earlier offset") })
                        .width(move || width.get())
                        .offset(0.0),
                )
                .on_hover(move |h| hit.set(h))
                .build()
                .on_hover(move |inside| {
                    if inside {
                        points.push(3, 1.0);
                        width.set(20.0);
                    }
                })
                .size(100.0)
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    scene.settle()?;
    scene.hover(30.0, 60.0);
    assert_eq!(hit.get().map(|h| (h.index, h.at.0)), Some((0, 30.0)));
    let frame = scene.frame("publish geometry")?;
    assert_eq!(frame.layout.measures, 0);
    assert_eq!(frame.layout.placements, 0);
    assert_eq!(frame.paint.repainted, 1);
    scene.hover(85.0, 60.0);
    assert_eq!(hit.get().map(|h| (h.index, h.at.0)), Some((1, 85.0)));
    Ok(())
}

#[test]
fn a_width_reader_can_panic_and_recover_without_publishing_partial_marks() -> Result<(), gui::ScenarioError> {
    let width = Signal::new(10.0);
    let ready = Signal::new(true);
    let points = series();
    points.push(1, 1.0);
    let mut scene = Scenario::measuring(
        move || {
            plot()
                .x(0, 2)
                .y(0.0, 2.0)
                .mark(bars(points).width(move || width.get()).offset(0.0))
                .mark(
                    bars(points)
                        .width(move || {
                            assert!(ready.get(), "bar reader");
                            4.0
                        })
                        .offset(-4.0),
                )
                .build()
                .size(100.0)
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    scene.settle()?;
    let before = scene.shot(false)?;
    scene.act("bad reader", || {
        width.set(24.0);
        ready.set(false);
    });
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.settle())).is_err());
    assert_eq!(before.data(), scene.shot(false)?.data());
    scene.act("recover", || ready.set(true));
    scene.settle()?;
    assert_ne!(before.pixel(70, 75), scene.shot(false)?.pixel(70, 75));
    Ok(())
}

#[test]
fn seeded_window_hit_owns_plot_hover() -> Result<(), gui::ScenarioError> {
    use std::{cell::RefCell, rc::Rc};
    // Each seed chooses the order of the obstructions. Move the mark at the
    // same time so an illicit query of the formerly hovered plot is visible.
    for seed in [3_usize, 5] {
        let mode = Signal::new(0_usize);
        let width = Signal::new(30.);
        let s = series();
        s.push(1, 1.);
        let make = |log: Rc<RefCell<Vec<Option<gui::chunk::plot::Hover>>>>| {
            Scenario::measuring(
                move || {
                    let log = log.clone();
                    let chart = plot()
                        .x(0, 2)
                        .y(0., 1.)
                        .mark(bars(s).width(move || width.get()).offset(0.))
                        .on_hover(move |h| log.borrow_mut().push(h))
                        .build()
                        .width(move || if mode.get() == 1 { 40. } else { 100. })
                        .height(100.);
                    let clip = gui::div()
                        .size(100.)
                        .height(move || if mode.get() == 2 { 30. } else { 100. })
                        .overflow(Overflow::Hidden)
                        .inert(move || mode.get() == 3)
                        .invisible(move || mode.get() == 4)
                        .child(chart);
                    gui::div()
                        .child(clip)
                        .child(
                            gui::div()
                                .position(Position::Absolute)
                                .left(move || if mode.get() == 5 { 0. } else { 100. })
                                .top(0.)
                                .size(100.),
                        )
                        .child(gui::deferred(
                            gui::Positioning::At { x: 110., y: 0. },
                            gui::div()
                                .size(15.)
                                .invisible(move || mode.get() != 6)
                                .layer(gui::Layer::new().modal(true)),
                        ))
                        .into_element()
                },
                140,
                110,
                1.,
            )
        };
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scene = make(log.clone())?;
        scene.settle()?;
        scene.hover(65., 70.);
        let mut expected = log.borrow().clone();
        for i in 0..6 {
            let obstruction = 1 + ((i + seed) % 6);
            for value in [obstruction, 0] {
                mode.set(value);
                width.set(if value == 0 { 30. } else { 38. });
                scene.frame("shown obstruction")?;
                let fresh_log = Rc::new(RefCell::new(Vec::new()));
                let mut fresh = make(fresh_log.clone())?;
                fresh.settle()?;
                fresh.hover(65., 70.);
                let next = fresh_log.borrow().last().copied().flatten();
                assert_eq!(next.is_some(), value == 0, "mode {value}");
                if expected.last().copied().flatten() != next {
                    expected.push(next);
                }
                assert_eq!(*log.borrow(), expected, "seed {seed}, mode {value}");
            }
        }
        scene.leave();
        scene.leave();
        scene.hover(65., 70.);
        assert!(log.borrow().windows(2).all(|pair| pair.first() != pair.last()));
    }
    Ok(())
}

#[test]
fn a_hover_write_changes_the_next_presented_plot_once() -> Result<(), gui::ScenarioError> {
    let rows = series();
    rows.push(1, 0.8);
    let width = Signal::new(24.);
    let shown = Signal::new(true);
    let generation = Signal::new(0_u64);
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let events = log.clone();
    let mut scene = Scenario::measuring(
        move || {
            let chart = gui::component::show(
                move || shown.get(),
                move || {
                    let key = generation.get_untracked();
                    let events = events.clone();
                    plot()
                        .x(0, 4)
                        .y(0., 1.)
                        .mark(bars(rows).width(move || width.get()).offset(0.))
                        .on_hover(move |h| {
                            events.borrow_mut().push((key, h.map(|v| v.index)));
                            if key == 0 && h.is_some() {
                                width.set(4.);
                            }
                        })
                        .build()
                        .key(key)
                        .size(100.)
                },
            );
            gui::div().child(chart).into_element()
        },
        100,
        100,
        1.,
    )?;
    scene.settle()?;
    scene.hover(90., 60.);
    assert!(log.borrow().is_empty());
    rows.push(3, 0.8);
    scene.frame("append at pointer")?;
    assert_eq!(*log.borrow(), [(0, Some(1))]);
    scene.frame("handler's narrow bar")?;
    assert_eq!(*log.borrow(), [(0, Some(1)), (0, None)]);
    for key in [1, 1, 2] {
        let before = log.borrow().len();
        shown.set(false);
        scene.frame("remove")?;
        assert_eq!(log.borrow().len(), before, "removed receiver was called");
        width.set(24.);
        generation.set(key);
        shown.set(true);
        scene.frame("replace")?;
        assert_eq!(log.borrow().len(), before + 1);
        assert_eq!(log.borrow().last(), Some(&(key, Some(1))));
    }
    Ok(())
}

#[test]
fn scrolled_plots_report_the_presented_anchor() -> Result<(), gui::ScenarioError> {
    let s = series();
    s.push(1, 1.);
    let make = |hits: Signal<Option<(u8, gui::chunk::plot::Hover)>>| {
        Scenario::measuring(
            move || {
                let chart = || plot().x(0, 2).y(0., 1.).mark(bars(s).width(30.).offset(0.));
                gui::div()
                    .size(100.)
                    .overflow_y(Overflow::Scroll)
                    .child(
                        chart()
                            .on_hover(move |h| hits.set(h.map(|h| (0, h))))
                            .build()
                            .size(100.),
                    )
                    .child(
                        chart()
                            .on_hover(move |h| hits.set(h.map(|h| (1, h))))
                            .build()
                            .size(100.),
                    )
                    .into_element()
            },
            100,
            100,
            1.,
        )
    };
    let hit = Signal::new(None);
    let mut scene = make(hit)?;
    scene.settle()?;
    let mut seed = 615_u32;
    for target in [1, 0, 1] {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let x = 60.5 + f32::from(seed.to_le_bytes()[1] % 10);
        scene.hover(x, 55.);
        assert!(scene.wheel(if target == 1 { 100. } else { -100. }));
        let result = hit.get();
        assert_eq!(result.map(|(i, h)| (i, h.at)), Some((target, (65., 0.))));
        let expected = Signal::new(None);
        let mut fresh = make(expected)?;
        fresh.settle()?;
        if target == 1 {
            fresh.hover(1., 55.);
            assert!(fresh.wheel(100.));
        }
        fresh.hover(x, 55.);
        assert_eq!(result, expected.get());
        scene.settle()?;
        assert_eq!(hit.get(), result);
    }
    Ok(())
}

#[test]
fn append_updates_hover_at_presentation_and_paints_its_sibling_next_frame() -> Result<(), gui::ScenarioError> {
    let points = series();
    points.push(1, 0.75);
    let hit = Signal::new(None);
    let mut scene = Scenario::measuring(
        move || {
            let chart = plot()
                .x(0, 4)
                .y(0.0, 1.0)
                .mark(bars(points).color(Color::BLACK).width(12.0).offset(0.0))
                .on_hover(move |h| hit.set(h))
                .build()
                .size(100.0);
            gui::div()
                .child(chart)
                .child(gui::div().size(10.0).background(move || {
                    if hit.get().is_some() {
                        Color::BLACK
                    } else {
                        Color::WHITE
                    }
                }))
                .into_element()
        },
        100,
        120,
        1.0,
    )?;
    scene.settle()?;
    scene.hover(80.5, 60.5);
    assert_eq!(hit.get(), None);
    points.push(3, 0.75);
    scene.frame("append under pointer")?;
    assert_eq!(scene.shot(false)?.pixel(80, 60), Some([0, 0, 0, 255]));
    assert_eq!(hit.get().map(|h| h.index), Some(1));
    assert_eq!(scene.shot(false)?.pixel(5, 105), Some([255; 4]));
    scene.frame("paint hover response")?;
    assert_eq!(scene.shot(false)?.pixel(5, 105), Some([0, 0, 0, 255]));
    Ok(())
}

#[test]
fn resting_plot_hit_recovers_from_handler_panic_and_clears_on_leave() -> Result<(), gui::ScenarioError> {
    let width = Signal::new(20.0);
    let fail = Signal::new(false);
    let points = series();
    points.push(1, 1.0);
    let hit = Signal::new(None);
    let moves = Signal::new(0_u32);
    let mut scene = Scenario::measuring(
        move || {
            let plot = plot()
                .x(0, 2)
                .y(0.0, 2.0)
                .mark(bars(points).width(move || width.get()).offset(0.0))
                .on_hover(move |h| {
                    hit.set(h);
                    assert!(!fail.get_untracked(), "plot hover handler");
                })
                .build()
                .on_pointer_move(move |_| moves.set(moves.get_untracked() + 1))
                .size(100.0);
            gui::div().size(pct(100.0)).child(plot).into_element()
        },
        120,
        100,
        1.0,
    )?;
    scene.settle()?;
    scene.hover(65.0, 75.0);
    assert!(hit.get().is_some());
    fail.set(true);
    width.set(4.0);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.frame("narrow"))).is_err());
    assert_eq!(hit.get(), None);
    fail.set(false);
    width.set(20.0);
    scene.frame("recover")?;
    assert!(hit.get().is_some());
    assert_eq!(moves.get(), 1);
    scene.hover(110.0, 75.0);
    assert_eq!(hit.get(), None);
    fail.set(true);
    width.set(2.0);
    scene.settle()?;
    Ok(())
}

#[test]
fn late_width_change_after_removal_does_not_run_the_reader() -> Result<(), gui::ScenarioError> {
    let shown = Signal::new(true);
    let slot = Signal::new(16.0);
    let reads = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let watched = reads.clone();
    let calls = Signal::new(0_u32);
    let s = series();
    s.push(1, 0.5);
    let mut scene = Scenario::measuring(
        move || {
            gui::div()
                .size(64.0)
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        let watched = watched.clone();
                        plot()
                            .x(0, 2)
                            .y(0.0, 1.0)
                            .mark(bars(s).width(move || {
                                watched.set(watched.get() + 1);
                                slot.get()
                            }))
                            .on_hover(move |_| calls.set(calls.get_untracked() + 1))
                            .build()
                            .size(64.0)
                            .into_element()
                    },
                ))
                .into_element()
        },
        64,
        64,
        1.0,
    )?;
    scene.settle()?;
    scene.hover(32.0, 45.0);
    assert_eq!(calls.get(), 1);
    shown.set(false);
    scene.settle()?;
    let before = reads.get();
    let delivered = calls.get();
    assert!(before > 0);
    slot.set(24.0);
    assert_eq!(scene.frame("late width")?.paint.recorded, 0);
    assert_eq!(reads.get(), before);
    assert_eq!(calls.get(), delivered);
    Ok(())
}

#[test]
fn scheme_switch_repaints_mounted_marks_like_a_fresh_plot() -> Result<(), gui::ScenarioError> {
    let red = Color::hex(0xcc2222);
    let blue = Color::hex(0x2255cc);
    let ink = Signal::new(red);
    let top = series();
    let bottom = series();
    let points = series();
    top.append(&[0, 4], &[3.0, 3.0]);
    bottom.append(&[0, 4], &[1.0, 1.0]);
    points.push(2, 4.0);
    let scenario = |bound| {
        Scenario::measuring(
            move || {
                let fill = area(top).on(bottom);
                let edge = line(bottom).width(3.0);
                let bar = bars(points).width(8.0);
                let (fill, edge, bar) = if bound {
                    (
                        fill.color(move || ink.get().opacity(0.4))
                            .stroke(move || ink.get(), 3.0),
                        edge.color(move || ink.get()),
                        bar.color(move || ink.get()),
                    )
                } else {
                    (
                        fill.color(blue.opacity(0.4)).stroke(blue, 3.0),
                        edge.color(blue),
                        bar.color(blue),
                    )
                };
                plot()
                    .x(0, 4)
                    .y(0.0, 5.0)
                    .base(0.0)
                    .mark(fill)
                    .mark(edge)
                    .mark(bar)
                    .build()
                    .width(100.0)
                    .height(100.0)
                    .into_element()
            },
            100,
            100,
            1.0,
        )
    };
    let mut live = scenario(true)?;
    live.settle()?;
    let before = live.shot(false)?;
    let ids = |s: &Scenario| s.last().walk().map(|n| n.id).collect::<Vec<_>>();
    let mounted = ids(&live);
    ink.set(blue);
    let changed = live.frame("scheme switch")?;
    assert_eq!(changed.paint.repainted, 1);
    assert_eq!(changed.paint.relaid, 0);
    assert_eq!(changed.layout.measures, 0);
    assert_eq!(changed.layout.placements, 0);
    assert!(changed.setups.is_empty());
    assert_eq!(ids(&live), mounted);
    let after = live.shot(false)?;
    // Inside the stacked fill, its top stroke, the standalone line and the bar.
    for (x, y) in [(25, 60), (25, 40), (25, 80), (50, 30)] {
        assert_ne!(before.pixel(x, y), after.pixel(x, y), "pixel ({x}, {y})");
    }
    assert_eq!(live.frame("steady")?.paint.recorded, 0);
    let mut cold = scenario(false)?;
    cold.settle()?;
    assert_eq!(after.data(), cold.shot(false)?.data());
    Ok(())
}

const INK: Option<[u8; 4]> = Some([255, 0, 0, 255]);
const BLUE: Option<[u8; 4]> = Some([0, 0, 255, 255]);
const PAPER: Option<[u8; 4]> = Some([255, 255, 255, 255]);

/// A device pixel's column and row.
type Pixel = (u32, u32);

/// A 100 px plot of `marks` over x 0..`end` and y 0..1, standing on `base`,
/// its hover written to `hit`.
fn corner_scene(
    end: i64,
    base: f64,
    marks: impl Fn() -> Vec<gui::chunk::plot::Mark> + Clone + 'static,
    hit: Signal<Option<gui::chunk::plot::Hover>>,
) -> Result<Scenario, gui::ScenarioError> {
    Scenario::measuring(
        move || {
            marks()
                .into_iter()
                .fold(plot().x(0, end).y(0.0, 1.0).base(base), gui::chunk::plot::Plot::mark)
                .on_hover(move |h| hit.set(h))
                .build()
                .size(100.0)
                .into_element()
        },
        100,
        100,
        1.0,
    )
}

/// Each pixel is what it must be, and hovering its centre hits a bar where
/// it is inked and nothing where it is paper: the hit test is the shape the
/// shader paints (failure class 26).
fn expect_pixels(
    scene: &mut Scenario,
    hit: Signal<Option<gui::chunk::plot::Hover>>,
    cases: &[(Pixel, Option<[u8; 4]>)],
) -> Result<(), gui::ScenarioError> {
    scene.settle()?;
    let picture = scene.shot(false)?;
    for &((x, y), want) in cases {
        assert_eq!(picture.pixel(x, y), want, "pixel ({x}, {y})");
        #[expect(clippy::as_conversions, reason = "pixel indices below 100")]
        scene.hover(x as f32 + 0.5, y as f32 + 0.5);
        assert_eq!(hit.get().is_some(), want != PAPER, "hover at ({x}, {y})");
    }
    Ok(())
}

/// Issue 362: a number rounds every corner of a bar, at its base too
/// (Recharts' `radius={4}`, the shadcn bar chart examples).
#[test]
fn a_radius_rounds_every_corner_of_a_bar() -> Result<(), gui::ScenarioError> {
    let data = series();
    data.push(1, 0.8);
    let hit = Signal::new(None);
    let red = Color::hex(0xff0000);
    let mut scene = corner_scene(
        2,
        0.0,
        move || vec![bars(data).width(40.0).radius(10.0).color(red)],
        hit,
    )?;
    // The bar spans x 30..70 and y 20..100.
    expect_pixels(
        &mut scene,
        hit,
        &[
            ((30, 20), PAPER),
            ((69, 20), PAPER),
            ((30, 99), PAPER),
            ((69, 99), PAPER),
            ((50, 20), INK),
            ((50, 99), INK),
            ((30, 60), INK),
            ((69, 60), INK),
        ],
    )
}

/// Named corners describe a bar standing on its base; a bar below its base
/// is their mirror, so radii at the top round the value end of both
/// (Recharts' signed rectangle; gpui-component rounds a negative bar's base).
#[test]
fn named_corners_round_the_value_end_above_and_below_the_base() -> Result<(), gui::ScenarioError> {
    let data = series();
    data.append(&[1, 3], &[0.8, 0.2]);
    let hit = Signal::new(None);
    let red = Color::hex(0xff0000);
    let tip = gui::Corners {
        top_left: 10.0,
        top_right: 10.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    let mut scene = corner_scene(
        4,
        0.5,
        move || vec![bars(data).width(40.0).corners(tip).color(red)],
        hit,
    )?;
    // Above: x 5..45, y 20..50. Below: x 55..95, y 50..80.
    expect_pixels(
        &mut scene,
        hit,
        &[
            ((5, 20), PAPER),
            ((44, 20), PAPER),
            ((5, 49), INK),
            ((44, 49), INK),
            ((55, 79), PAPER),
            ((94, 79), PAPER),
            ((55, 50), INK),
            ((94, 50), INK),
        ],
    )
}

/// A stack rounds only its outer ends (shadcn's `chart-bar-stacked`: the
/// lower series `[0, 0, 4, 4]`, the upper `[4, 4, 0, 0]`).
#[test]
fn a_stack_rounds_its_outer_ends_only() -> Result<(), gui::ScenarioError> {
    let lower = series();
    lower.push(1, 0.4);
    let upper = series();
    upper.push(1, 0.8);
    let hit = Signal::new(None);
    let (red, blue) = (Color::hex(0xff0000), Color::hex(0x0000ff));
    let r = 10.0;
    let mut scene = corner_scene(
        2,
        0.0,
        move || {
            vec![
                bars(lower)
                    .width(40.0)
                    .corners(gui::Corners {
                        top_left: 0.0,
                        top_right: 0.0,
                        bottom_right: r,
                        bottom_left: r,
                    })
                    .color(blue),
                bars(upper)
                    .width(40.0)
                    .on(lower)
                    .corners(gui::Corners {
                        top_left: r,
                        top_right: r,
                        bottom_right: 0.0,
                        bottom_left: 0.0,
                    })
                    .color(red),
            ]
        },
        hit,
    )?;
    // Lower: y 60..100; upper: y 20..60; both x 30..70.
    expect_pixels(
        &mut scene,
        hit,
        &[
            ((30, 99), PAPER),
            ((69, 99), PAPER),
            ((30, 60), BLUE),
            ((69, 60), BLUE),
            ((30, 59), INK),
            ((69, 59), INK),
            ((30, 20), PAPER),
            ((69, 20), PAPER),
        ],
    )
}

/// Each corner clamps to half the bar's short side (Recharts' `maxRadius`):
/// a 1 px bar of radius 8 is a 1 px bar, a 4 px tall one keeps its body,
/// and a radius below zero or not a number is square.
#[test]
fn each_corner_clamps_to_half_the_bars_short_side() -> Result<(), gui::ScenarioError> {
    let thin = series();
    thin.push(1, 0.8);
    let short = series();
    short.push(3, 0.04);
    let hit = Signal::new(None);
    let red = Color::hex(0xff0000);
    let mut scene = corner_scene(
        4,
        0.0,
        move || {
            vec![
                bars(thin).width(1.0).offset(0.0).radius(8.0).color(red),
                bars(short).width(40.0).radius(10.0).color(red),
            ]
        },
        hit,
    )?;
    // Thin: x 25..26, y 20..100. Short: x 55..95, y 96..100.
    expect_pixels(
        &mut scene,
        hit,
        &[
            ((25, 60), INK),
            ((24, 60), PAPER),
            ((26, 60), PAPER),
            ((25, 19), PAPER),
            ((60, 96), INK),
            ((75, 98), INK),
            ((60, 95), PAPER),
            ((54, 98), PAPER),
        ],
    )?;

    let odd = series();
    odd.push(1, 0.8);
    let hit = Signal::new(None);
    let mut scene = corner_scene(
        2,
        0.0,
        move || {
            vec![
                bars(odd)
                    .width(40.0)
                    .corners(gui::Corners {
                        top_left: f32::NAN,
                        top_right: -4.0,
                        bottom_right: f32::INFINITY,
                        bottom_left: 0.0,
                    })
                    .color(red),
            ]
        },
        hit,
    )?;
    // x 30..70, y 20..100: the infinite corner is half the width (20).
    expect_pixels(
        &mut scene,
        hit,
        &[
            ((30, 20), INK),
            ((69, 20), INK),
            ((30, 99), INK),
            ((69, 99), PAPER),
            ((66, 96), PAPER),
            ((45, 99), INK),
        ],
    )
}

/// Issue 362: corners read through a reader change on a mounted plot by a
/// repaint of its chunk alone: no setup, unmount, layout or new node, and
/// each step paints and hits as a fresh plot given the same radii does.
#[test]
fn tracked_corners_repaint_a_mounted_plot_like_a_fresh_one() -> Result<(), gui::ScenarioError> {
    let corners = Signal::new(gui::Corners::all(0.0));
    let data = series();
    data.append(&[1, 3], &[0.8, 0.2]);
    let hit = Signal::new(None);
    let fresh_hit = Signal::new(None);
    let red = Color::hex(0xff0000);
    let ink = Signal::new(Color::hex(0xff0001));
    let make = |live: bool, fixed: gui::Corners| {
        let to = if live { hit } else { fresh_hit };
        corner_scene(
            4,
            0.5,
            move || {
                let m = bars(data).width(40.0);
                vec![if live {
                    m.corners(move || corners.get()).color(move || ink.get())
                } else {
                    m.corners(fixed).color(red)
                }]
            },
            to,
        )
    };
    let mut mounted = make(true, gui::Corners::all(0.0))?;
    mounted.settle()?;
    let ids = |s: &Scenario| s.last().walk().map(|n| n.id).collect::<Vec<_>>();
    let original = ids(&mounted);
    // A colour change is what a change of the mark's parameters alone costs.
    mounted.act("colour", || ink.set(red));
    let colour = mounted.frame("colour")?;
    assert_eq!(colour.paint.repainted, 1);
    mounted.settle()?;
    let mut seed = 362_u32;
    for step in 0..10 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let [a, b, c, d] = seed.to_le_bytes().map(|v| f32::from(v % 24));
        let next = gui::Corners {
            top_left: a,
            top_right: b,
            bottom_right: c,
            bottom_left: d,
        };
        let before = gui::component::stats();
        mounted.act("corners", || corners.set(next));
        let frame = mounted.frame("corners")?;
        let after = gui::component::stats();
        assert_eq!(
            (after.setups - before.setups, after.unmounts - before.unmounts),
            (0, 0),
            "step {step}"
        );
        assert!(frame.setups.is_empty());
        assert_eq!(frame.bindings, colour.bindings, "step {step}");
        // The mark's parameter words alone: no more than a colour change uploads.
        assert!(frame.drawn.uploaded <= colour.drawn.uploaded, "step {step}");
        assert_eq!(frame.drawn.encoded, colour.drawn.encoded, "step {step}");
        assert_eq!(frame.paint.repainted, 1, "step {step}");
        assert_eq!(frame.paint.relaid, 0, "step {step}");
        assert_eq!((frame.layout.measures, frame.layout.placements), (0, 0), "step {step}");
        assert_eq!(ids(&mounted), original);
        let picture = mounted.shot(false)?;
        fresh_hit.set(None);
        let mut cold = make(false, next)?;
        cold.settle()?;
        assert_eq!(picture.data(), cold.shot(false)?.data(), "step {step}: {next:?}");
        for (x, y) in [
            (5.5, 20.5),
            (44.5, 20.5),
            (5.5, 49.5),
            (55.5, 79.5),
            (94.5, 79.5),
            (55.5, 50.5),
        ] {
            mounted.hover(x, y);
            cold.hover(x, y);
            assert_eq!(hit.get(), fresh_hit.get(), "step {step} at ({x}, {y})");
        }
        assert_eq!(mounted.frame("steady")?.paint.recorded, 0);
    }
    Ok(())
}

/// PLOT-MARK-RADIUS r1 (Codex F2): a radius or a colour change keeps the
/// bars' M4 columns: its upload is the same at 100 px as at 800 px, and
/// equal for either change.
#[test]
fn a_style_change_uploads_no_columns() -> Result<(), gui::ScenarioError> {
    let measure = |width: u16, radius: bool| -> Result<u64, gui::ScenarioError> {
        let data = series();
        data.append(&[1, 2], &[0.8, 0.6]);
        let r = Signal::new(0.0_f32);
        let ink = Signal::new(Color::BLACK);
        let mut s = Scenario::measuring(
            move || {
                plot()
                    .x(0, 3)
                    .y(0.0, 1.0)
                    .mark(bars(data).radius(move || r.get()).color(move || ink.get()))
                    .build()
                    .width(f32::from(width))
                    .height(64.0)
                    .into_element()
            },
            u32::from(width),
            64,
            1.0,
        )?;
        s.settle()?;
        s.act("style", || {
            if radius {
                r.set(4.0);
            } else {
                ink.set(Color::hex(0xff0000));
            }
        });
        let frame = s.frame("style")?;
        assert_eq!(frame.paint.repainted, 1);
        Ok(frame.drawn.uploaded)
    };
    let base = measure(100, true)?;
    eprintln!("style change at 100 px uploads {base} B");
    assert_eq!(measure(800, true)?, base, "radius change at 800 px");
    assert_eq!(measure(100, false)?, base, "colour change at 100 px");
    assert_eq!(measure(800, false)?, base, "colour change at 800 px");
    Ok(())
}

/// The kept columns are kept only while the data is: a radius change in the
/// frame that replaces, appends to or drops from the bars' series (or their
/// floor), or that moves the view, draws as a fresh plot of the new data.
#[test]
fn a_style_change_with_a_data_change_draws_the_new_data() -> Result<(), gui::ScenarioError> {
    let r = Signal::new(0.0_f32);
    let x1 = Signal::new(4_i64);
    let data = series();
    data.append(&[1, 3], &[0.8, 0.4]);
    let floor = series();
    floor.append(&[1, 3], &[0.1, 0.1]);
    let red = Color::hex(0xff0000);
    let mounted_view = move |live: bool, radius: f32, end: i64| {
        let copy = |s: gui::chunk::plot::Series| {
            let snap = s.snapshot_untracked();
            let (xs, ys): (Vec<i64>, Vec<f64>) = (0..snap.len()).filter_map(|i| snap.get(i)).unzip();
            let fresh = series();
            fresh.append(&xs, &ys);
            fresh
        };
        let (data, floor) = if live { (data, floor) } else { (copy(data), copy(floor)) };
        Scenario::measuring(
            move || {
                let m = bars(data).width(30.0).on(floor).color(red);
                let m = if live {
                    m.radius(move || r.get())
                } else {
                    m.radius(radius)
                };
                let p = plot().y(0.0, 1.0).base(0.0);
                let p = if live {
                    p.x_with(move || (0, x1.get()))
                } else {
                    p.x(0, end)
                };
                p.mark(m).build().size(100.0).into_element()
            },
            100,
            100,
            1.0,
        )
    };
    let mut live = mounted_view(true, 0.0, 4)?;
    live.settle()?;
    let edits: [(&str, &dyn Fn()); 5] = [
        ("replace", &|| data.set(&[1, 3], &[0.3, 0.9])),
        ("append", &|| data.push(5, 0.6)),
        ("floor", &|| floor.set(&[1, 3, 5], &[0.2, 0.0, 0.3])),
        ("view", &|| x1.set(6)),
        ("none", &|| {}),
    ];
    for (step, (what, edit)) in edits.iter().enumerate() {
        let radius = 2.0 + f32::from(u8::try_from(step).unwrap_or(0));
        live.act(*what, || {
            edit();
            r.set(radius);
        });
        live.settle()?;
        let mut cold = mounted_view(false, radius, x1.get())?;
        cold.settle()?;
        assert_eq!(live.shot(false)?.data(), cold.shot(false)?.data(), "{what}");
    }
    Ok(())
}

/// A corner reader that panics publishes no partial marks, and the plot
/// recovers when it reads again (failure class 1).
#[test]
fn a_corner_reader_can_panic_and_recover_without_publishing_partial_marks() -> Result<(), gui::ScenarioError> {
    let radius = Signal::new(0.0_f32);
    let ready = Signal::new(true);
    let points = series();
    points.push(1, 0.8);
    let hit = Signal::new(None);
    let red = Color::hex(0xff0000);
    let mut scene = corner_scene(
        2,
        0.0,
        move || {
            vec![
                bars(points).width(40.0).radius(move || radius.get()).color(red),
                bars(points)
                    .width(10.0)
                    .corners(move || {
                        assert!(ready.get(), "corner reader");
                        gui::Corners::all(2.0)
                    })
                    .color(red),
            ]
        },
        hit,
    )?;
    scene.settle()?;
    let before = scene.shot(false)?;
    assert_eq!(before.pixel(30, 99), INK);
    scene.act("bad reader", || {
        radius.set(10.0);
        ready.set(false);
    });
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.settle())).is_err());
    assert_eq!(before.data(), scene.shot(false)?.data());
    scene.act("recover", || ready.set(true));
    scene.settle()?;
    assert_eq!(scene.shot(false)?.pixel(30, 99), PAPER);
    Ok(())
}
