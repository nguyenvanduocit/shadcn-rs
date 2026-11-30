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
    let make = |live: bool, size: f32, n: u16| {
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
    let ids = |s: &Scenario| s.last().nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    let original = ids(&mounted);
    let mut seed = 615_u32;
    for step in 0..9 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        if step % 3 == 1 {
            points.push(2 * i64::from(rows.get()) + 1, 0.8);
            rows.set(rows.get() + 1);
        } else {
            slot.set(128.0 + f32::from(seed.to_le_bytes()[2] / 2));
        }
        mounted.settle()?;
        assert_eq!(ids(&mounted), original);
        let picture = mounted.shot(false)?;
        let n = rows.get();
        let size = slot.get();
        let mut cold = make(false, size, n)?;
        cold.settle()?;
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
            let probe = |s: &mut Scenario| {
                hit.set(None);
                s.hover(x, 32.0);
                hit.get()
            };
            let live = probe(&mut mounted);
            assert_eq!(live, probe(&mut cold));
            assert_eq!(
                live.map(|h| (h.mark, h.index)),
                Some((usize::from(side), u32::from(row)))
            );
            assert!(live.is_some_and(|h| (h.at.0 - x).abs() < 0.001));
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
fn late_width_change_after_removal_does_not_run_the_reader() -> Result<(), gui::ScenarioError> {
    let shown = Signal::new(true);
    let slot = Signal::new(16.0);
    let reads = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let watched = reads.clone();
    let s = series();
    s.push(1, 0.5);
    let mut scene = Scenario::measuring(
        move || {
            if shown.get() {
                let watched = watched.clone();
                plot()
                    .mark(bars(s).width(move || {
                        watched.set(watched.get() + 1);
                        slot.get()
                    }))
                    .build()
                    .size(64.0)
                    .into_element()
            } else {
                gui::div().size(64.0).into_element()
            }
        },
        64,
        64,
        1.0,
    )?;
    scene.settle()?;
    shown.set(false);
    scene.settle()?;
    let before = reads.get();
    assert!(before > 0);
    slot.set(24.0);
    assert_eq!(scene.frame("late width")?.paint.recorded, 0);
    assert_eq!(reads.get(), before);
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
    let ids = |s: &Scenario| s.last().nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    let mounted = ids(&live);
    ink.set(blue);
    let changed = live.frame("scheme switch")?;
    assert_eq!(changed.paint.repainted, 1);
    assert_eq!(changed.paint.relaid, 0);
    assert_eq!(changed.layout.measures, 0);
    assert_eq!(changed.layout.placements, 0);
    assert!(changed.rendered.is_empty());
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
