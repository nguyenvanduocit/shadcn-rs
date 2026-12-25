//! Prove that the pixel referee notices a transient change within a moving frame.
#![expect(clippy::expect_used, reason = "test fixture")]
use gui::Pixels;
use gui::testing::MotionCheck;

#[cfg(debug_assertions)]
#[test]
fn pending_input_changes_the_state_compared_by_the_tick() {
    use gui::prelude::*;
    let dark = gui::Signal::new(false);
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div().size(32.0).background(move || {
                if dark.get() {
                    gui::Color::BLACK
                } else {
                    gui::Color::WHITE
                }
            })
        },
        32,
        32,
        1.0,
    )
    .expect("window");
    s.settle().expect("initial");
    s.act("update", move || dark.set(true));
    s.check_motion_tick(&mut MotionCheck::new("pending", "update", 17), 16_666_666)
        .expect("new UI state");
}

#[cfg(debug_assertions)]
fn text_panel() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .position(gui::Position::Absolute)
        .left(8.49)
        .top(8.25)
        .size(60.5)
        .overflow(gui::Overflow::Hidden)
        .radius(8.0)
        .background(gui::Color::BLACK)
        .child(
            gui::div()
                .size(31.49)
                .background(gui::Color::WHITE)
                .child(gui::text("Abc")),
        )
}

#[cfg(debug_assertions)]
#[test]
fn moving_text_zoom() {
    use gui::prelude::*;
    let open = gui::Signal::new(false);
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div().background(gui::Color::WHITE).child(gui::component::show(
                move || open.get(),
                || {
                    text_panel()
                        .duration_ms(300.0)
                        .animation(gui::Animation::enter().zoom(0.9))
                },
            ))
        },
        80,
        80,
        1.0,
    )
    .expect("window");
    s.play_motion();
    s.settle().expect("closed");
    open.set(true);
    s.settle().expect("open");
    let mut check = MotionCheck::new("text", "zoom", 17);
    for ms in [49_u64, 147] {
        s.check_motion_tick(&mut check, ms.saturating_mul(1_000_000))
            .expect("zoom");
    }
}

#[cfg(debug_assertions)]
#[test]
fn moving_text_rotation() {
    use gui::prelude::*;
    let angle = gui::Signal::new(0.0);
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div().background(gui::Color::WHITE).child(
                text_panel()
                    .duration_ms(150.0)
                    .transition(gui::Properties::TRANSFORM)
                    .rotate(move || angle.get()),
            )
        },
        80,
        80,
        1.0,
    )
    .expect("window");
    s.play_motion();
    s.settle().expect("rest");
    angle.set(360.0);
    s.settle().expect("turn");
    let start = gui::clock::current_nanos();
    let mut check = MotionCheck::new("text", "rotation", 17);
    for ms in [35_u64, 68, 99] {
        s.check_motion_tick(&mut check, start.saturating_add(ms.saturating_mul(1_000_000)))
            .expect("rotation");
    }
}

#[cfg(debug_assertions)]
#[test]
fn stationary_midpoint() {
    use gui::prelude::*;
    let angle = gui::Signal::new(0.0);
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div().background(gui::Color::WHITE).child(
                gui::div()
                    .position(gui::Position::Absolute)
                    .left(8.49)
                    .top(8.25)
                    .size(120.5)
                    .radius(8.0)
                    .overflow(gui::Overflow::Hidden)
                    .background(gui::Color::BLACK)
                    .duration_ms(2000.0)
                    .ease(gui::Easing::CubicBezier(1.0, 0.0, 0.0, 1.0))
                    .transition(gui::Properties::TRANSFORM)
                    .rotate(move || angle.get())
                    .child(
                        gui::div()
                            .size(92.49)
                            .background(gui::Color::WHITE)
                            .text_size(40.0)
                            .child(gui::text("Abc")),
                    ),
            )
        },
        144,
        144,
        1.0,
    )
    .expect("window");
    s.play_motion();
    s.settle().expect("rest");
    angle.set(3600.0);
    s.settle().expect("turn");
    let at = gui::clock::current_nanos().saturating_add(1_000_000_000);
    s.check_motion_tick(&mut MotionCheck::new("text", "stationary-midpoint", 17), at)
        .expect("ten-turn midpoint");
}

fn image(left: u8, right: u8) -> Pixels {
    Pixels::from_vec(2, 1, vec![left, left, left, 255, right, right, right, 255]).expect("pixels")
}

#[cfg(debug_assertions)]
#[test]
fn clipped_viewport_nested_zoom_retires_continuously() {
    use gui::prelude::*;
    use gui::scene::Renderer;
    let open = gui::Signal::new(false);
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div().background(gui::Color::WHITE).child(gui::component::show(
                move || open.get(),
                || {
                    gui::div()
                        .position(gui::Position::Absolute)
                        .left(8.49)
                        .top(8.25)
                        .size(60.5)
                        .overflow(gui::Overflow::Hidden)
                        .radius(8.0)
                        .background(gui::Color::BLACK)
                        .duration_ms(100.0)
                        .animation(gui::Animation::enter().zoom(0.9))
                        .child(
                            gui::div()
                                .size(55.5)
                                .duration_ms(300.0)
                                .animation(gui::Animation::enter().fade(0.0).zoom(0.95))
                                .child(
                                    gui::div()
                                        .size(31.49)
                                        .background(gui::Color::WHITE)
                                        .child(gui::text("Abc")),
                                ),
                        )
                },
            ))
        },
        80,
        80,
        1.0,
    )
    .expect("window");
    s.play_motion();
    s.settle().expect("closed");
    open.set(true);
    s.settle().expect("open");
    let mut check = MotionCheck::new("viewport", "nested-zoom", 17);
    let mut gpu = gui::gpu::GpuRenderer::headless().expect("GPU");
    for ms in [0_u64, 99, 100, 299, 300] {
        let at = ms.saturating_mul(1_000_000);
        let scene = s.compositor().compose(at).clone();
        let projected = gpu.capture(&scene, None, s.compositor().glyphs()).expect("projection");
        s.check_motion_tick(&mut check, at).expect("continuous panel");
        if matches!(ms, 100 | 300) {
            let scene = s.compositor().committed().clone();
            let ui = gpu.capture(&scene, None, s.compositor().glyphs()).expect("UI commit");
            assert!(projected.data() == ui.data(), "deadline at {ms} ms");
        }
    }
}

#[test]
fn whole_turn_deadline() {
    check_identity_deadline(1.0, 360.0);
}

#[test]
fn near_unit_scale_deadline() {
    check_identity_deadline(1.0000001, 0.0);
}

fn check_identity_deadline(scale: f32, angle: f32) {
    use gui::prelude::*;
    use gui::scene::Renderer;
    let mount = |at_destination| {
        let arrived = gui::Signal::new(at_destination);
        let mut s = gui::Scenario::measuring(
            move || {
                gui::div().background(gui::Color::WHITE).child(
                    gui::div()
                        .position(gui::Position::Absolute)
                        .left(8.49)
                        .top(8.25)
                        .size(60.5)
                        .overflow(gui::Overflow::Hidden)
                        .radius(8.0)
                        .background(gui::Color::BLACK)
                        .transition(gui::Properties::TRANSFORM)
                        .duration_ms(180.0)
                        .ease(gui::Easing::Linear)
                        .scale(move || if arrived.get() { scale } else { 0.85 })
                        .rotate(move || if arrived.get() { angle } else { 0.0 })
                        .child(
                            gui::div()
                                .size(75.5)
                                .background(gui::Color::WHITE)
                                .child(gui::text("Scrolling past edge")),
                        ),
                )
            },
            80,
            80,
            1.0,
        )
        .expect("window");
        s.play_motion();
        s.settle().expect("mount");
        (arrived, s)
    };
    let (_, mut cold) = mount(true);
    let reference = cold.shot(false).expect("cold destination");
    let (arrived, mut s) = mount(false);
    arrived.set(true);
    s.settle().expect("start transition");
    let end = s.motion_deadline().expect("live transform");
    let scene = s.compositor().compose(end).clone();
    let mut gpu = gui::gpu::GpuRenderer::headless().expect("GPU");
    let projected = gpu.capture(&scene, None, s.compositor().glyphs()).expect("projection");
    s.at(end);
    s.settle().expect("retirement");
    let scene = s.compositor().committed().clone();
    let ui = gpu.capture(&scene, None, s.compositor().glyphs()).expect("UI commit");
    assert!(ui.data() == reference.data(), "UI differs from cold mount");
    assert!(projected.data() == ui.data(), "deadline differs from UI and cold mount");
}

#[test]
fn idle_transition_preserves_resting_geometry() {
    use gui::prelude::*;
    let mut diffs = Vec::new();
    for (scale, angle, shift) in [(1.5, 0.0, 0.0), (1.0, 25.0, 0.0), (1.0, 0.0, 0.49)] {
        let mount = |transition| {
            let mut scene = gui::Scenario::measuring(
                move || {
                    gui::div().background(gui::Color::WHITE).child(
                        gui::div()
                            .size(50.0)
                            .scale(scale)
                            .rotate(angle)
                            .translate_x(gui::Calc::px(shift))
                            .transition(transition)
                            .duration_ms(200.0)
                            .child(
                                gui::div()
                                    .position(gui::Position::Absolute)
                                    .left(12.49)
                                    .top(14.51)
                                    .width(9.49)
                                    .height(12.49)
                                    .background(gui::Color::BLACK),
                            ),
                    )
                },
                80,
                80,
                1.0,
            )
            .expect("window");
            scene.play_motion();
            scene.settle().expect("rest");
            scene.shot(false).expect("resting pixels")
        };
        let plain = mount(gui::Properties::NONE);
        let idle = mount(gui::Properties::TRANSFORM);
        diffs.push(
            plain
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(idle.data().as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count(),
        );
    }
    assert_eq!(diffs, [0, 0, 0], "scale, rotation, fractional translation");
}

#[cfg(debug_assertions)]
#[test]
fn transition_list_switch_preserves_live_translation() {
    use gui::prelude::*;
    let displaced = gui::Signal::new(false);
    let switched = gui::Signal::new(false);
    let mut scene = gui::Scenario::measuring(
        move || {
            gui::div().background(gui::Color::WHITE).child(
                gui::div()
                    .size(16.0)
                    .background(gui::Color::BLACK)
                    .duration_ms(300.0)
                    .transition(move || {
                        if switched.get() {
                            gui::Properties::OPACITY
                        } else {
                            gui::Properties::TRANSFORM
                        }
                    })
                    .translate_y(move || gui::Calc::px(if displaced.get() { 48.0 } else { 0.0 })),
            )
        },
        80,
        80,
        1.0,
    )
    .expect("window");
    scene.play_motion();
    scene.settle().expect("rest");
    displaced.set(true);
    scene.settle().expect("translate");
    let mut check = MotionCheck::new("translation", "switch-list", 17);
    for ms in [0_u64, 16, 33, 50, 66, 83, 150, 299, 300, 316] {
        scene
            .check_motion_tick(&mut check, ms.saturating_mul(1_000_000))
            .expect("live trajectory");
        if ms == 50 {
            switched.set(true);
            scene.settle().expect("switch list");
        }
    }
}

#[test]
fn endpoint_recordings_match_both_cold_mounts() {
    use gui::prelude::*;
    use gui::scene::Renderer;
    fn group(scale: impl Fn() -> f32 + Clone + 'static, transition: gui::Properties) -> gui::Div {
        gui::div().background(gui::Color::WHITE).child(
            gui::div()
                .size(50.0)
                .translate_y({
                    let scale = scale.clone();
                    move || gui::Calc::px(if scale() > 1.0 { 0.49 } else { 0.0 })
                })
                .scale(scale)
                .transition(transition)
                .duration_ms(200.0)
                .ease(gui::Easing::Linear)
                .child(
                    gui::div()
                        .position(gui::Position::Absolute)
                        .left(12.49)
                        .top(14.51)
                        .width(9.49)
                        .height(12.49)
                        .background(gui::Color::BLACK),
                ),
        )
    }
    fn cold(scale: f32) -> Pixels {
        let mut s =
            gui::Scenario::measuring(move || group(move || scale, gui::Properties::NONE), 80, 80, 1.0).expect("window");
        s.settle().expect("cold mount");
        s.shot(false).expect("cold pixels")
    }
    let mut gpu = gui::gpu::GpuRenderer::headless().expect("GPU");
    let mut glyphs = gui::text::Glyphs::for_os();
    let mut ui_recordings = 0_usize;
    for (from, to, reverse) in [
        (0.95, 1.0, false),
        (1.0, 0.95, false),
        (0.95, 1.0, true),
        (1.0, 1.5, false),
    ] {
        let source = cold(from);
        let destination = cold(if reverse { from } else { to });
        let value = gui::Signal::new(from);
        let mut s = gui::Scenario::measuring(
            move || group(move || value.get(), gui::Properties::TRANSFORM),
            80,
            80,
            1.0,
        )
        .expect("window");
        s.play_motion();
        s.settle().expect("mount");
        value.set(to);
        s.settle().expect("start commit");
        assert!(s.shot(false).expect("start").data() == source.data(), "source grid");
        assert!(!s.compositor().committed().compositing.moving.is_empty());
        s.take_reports();
        for ms in [25_u64, 50, 75, 100] {
            s.at(ms.saturating_mul(1_000_000));
            s.settle().expect("display tick");
            for report in s.take_reports() {
                ui_recordings = ui_recordings.saturating_add(report.paint.recorded);
            }
        }
        if reverse {
            let before = s.shot(false).expect("before retarget");
            value.set(from);
            s.settle().expect("retarget commit");
            assert!(
                s.shot(false).expect("retarget").data() == before.data(),
                "retarget grid"
            );
        }
        assert!(!s.compositor().committed().compositing.moving.is_empty());
        let end = s.motion_deadline().expect("live run");
        let mut projected = s.compositor().compose(end).clone();
        let actual = gpu
            .capture(&projected, None, &mut glyphs)
            .expect("deadline without a UI commit");
        assert!(
            actual.data() == destination.data(),
            "destination grid {from} to {to}, reverse {reverse}"
        );
        if !reverse {
            projected.chunks.clone_from(&s.compositor().committed().chunks);
            let broken = gpu
                .capture(&projected, None, &mut glyphs)
                .expect("forced single recording");
            assert!(
                broken.data() != destination.data(),
                "cold mount detects the missing destination"
            );
        }
    }
    println!("MOTION-MEASURE mixed-grid: ui_recordings {ui_recordings}");
    assert_eq!(ui_recordings, 0);
}

#[cfg(debug_assertions)]
#[test]
fn noop_timer_does_not_mask_a_fractional_zoom_endpoint() {
    use gui::prelude::*;
    for timer in [false, true] {
        let open = gui::Signal::new(false);
        let mut s = gui::Scenario::measuring(
            move || {
                gui::div()
                    .size(80.0)
                    .background(gui::Color::WHITE)
                    .child(gui::component::show(
                        move || open.get(),
                        || {
                            gui::div()
                                .position(gui::Position::Absolute)
                                .left(10.5)
                                .top(4.5)
                                .width(40.5)
                                .height(30.5)
                                .background(gui::Color::BLACK)
                                .duration_ms(200.0)
                                .animation(gui::Animation::enter().zoom(0.8))
                        },
                    ))
            },
            80,
            48,
            1.0,
        )
        .expect("window");
        s.play_motion();
        s.settle().expect("closed");
        open.set(true);
        s.settle().expect("zoom");
        if timer {
            s.act("schedule", || {
                gui::clock::after(std::time::Duration::from_millis(200), || {});
            });
        }
        let mut check = MotionCheck::new("zoom", "endpoint", 17);
        s.check_motion_tick(&mut check, 0).expect("initial pose");
        s.check_motion_tick(&mut check, 200_000_000).expect("zoom retirement");
    }
}

#[cfg(debug_assertions)]
#[test]
fn same_clock_stack_hover_detects_the_old_layout_switch() {
    use gui::prelude::*;
    for switch_layout in [true, false] {
        let hover = gui::Signal::new(false);
        let mut s = gui::Scenario::measuring(
            move || {
                gui::div()
                    .display(gui::Display::Flex)
                    .flex_direction(move || {
                        if hover.get() && switch_layout {
                            gui::FlexDirection::Column
                        } else {
                            gui::FlexDirection::Row
                        }
                    })
                    .child(gui::div().size(16.0).background(gui::Color::BLACK))
                    .child(
                        gui::div()
                            .size(16.0)
                            .background(gui::Color::WHITE)
                            .position(move || {
                                if switch_layout && hover.get() {
                                    gui::Position::Relative
                                } else {
                                    gui::Position::Absolute
                                }
                            })
                            .left(0.0)
                            .top(0.0)
                            .transition(gui::Properties::TRANSFORM)
                            .duration_ms(400.0)
                            .translate_y(move || {
                                gui::Calc::px(if !hover.get() {
                                    -4.0
                                } else if switch_layout {
                                    0.0
                                } else {
                                    16.0
                                })
                            }),
                    )
            },
            64,
            64,
            1.0,
        )
        .expect("window");
        s.play_motion();
        s.settle().expect("gathered");
        s.wait(std::time::Duration::from_millis(450));
        s.settle().expect("gathered at hover time");
        let mut check = MotionCheck::new("sonner", "same-clock-layout", 17);
        check.expect_start(450_000_000, s.shot(false).expect("pre-hover"));
        hover.set(true);
        s.settle().expect("hovered");
        let result = s.check_motion_tick(&mut check, 450_000_000);
        if switch_layout {
            let error = result.expect_err("the old layout relocates the back toast at hover");
            assert!(error.contains("450000000ns pop:"), "{error}");
        } else {
            result.expect("continuous hover");
            s.check_motion_tick(&mut check, 650_000_000).expect("mid-transition");
            s.check_motion_tick(&mut check, 850_000_000).expect("expanded");
        }
    }
}

#[cfg(debug_assertions)]
#[test]
fn translating_content_stays_the_color_committed_at_the_start() {
    use gui::prelude::*;
    use std::time::Duration;
    for injected in [false, true] {
        for paint_sibling in [false, true] {
            let displaced = gui::Signal::new(false);
            let flash = gui::Signal::new(false);
            let mut scene = gui::Scenario::measuring(
                move || {
                    let root = gui::div().size(64.0).child(
                        gui::div()
                            .size(40.0)
                            .background(move || {
                                if flash.get() {
                                    gui::Color::WHITE
                                } else {
                                    gui::Color::BLACK
                                }
                            })
                            .transition(gui::Properties::TRANSFORM)
                            .duration_ms(200.0)
                            .ease(gui::Easing::Linear)
                            .translate_y(move || gui::Calc::px(if displaced.get() { 20.0 } else { 0.0 })),
                    );
                    if paint_sibling {
                        root.child(
                            gui::div()
                                .size(6.0)
                                .transition(gui::Properties::BACKGROUND)
                                .duration_ms(200.0)
                                .background(move || {
                                    if displaced.get() {
                                        gui::Color::BLACK
                                    } else {
                                        gui::Color::WHITE
                                    }
                                }),
                        )
                    } else {
                        root
                    }
                },
                64,
                64,
                1.0,
            )
            .expect("scenario");
            scene.play_motion();
            scene.settle().expect("start");
            scene.act("translate", move || {
                displaced.set(true);
                if injected {
                    gui::clock::after(Duration::from_millis(32), move || flash.set(true));
                    gui::clock::after(Duration::from_millis(48), move || flash.set(false));
                }
            });
            scene.settle().expect("commit transition");
            let mut check = MotionCheck::new(
                "moving-box",
                if paint_sibling {
                    "translate-and-paint"
                } else {
                    "translate"
                },
                17,
            );
            scene.check_motion_tick(&mut check, 16_000_000).expect("first frame");
            let at_flash = scene.check_motion_tick(&mut check, 32_000_000);
            if injected {
                assert!(at_flash.expect_err("interior flash").contains("pop"));
            } else {
                at_flash.expect("unmodified content");
                scene.check_motion_tick(&mut check, 48_000_000).expect("later frame");
            }
        }
    }
}

#[test]
fn flash_in_one_region_while_the_other_animates() {
    let mut check = MotionCheck::new("menu", "close", 31);
    for (at, left, right) in [(133, 0, 10), (150, 255, 20), (167, 0, 30)] {
        let shown = image(left, right);
        let result = check.frame(at, &shown, &shown, None, None);
        if at == 167 {
            let failure = result.expect_err("single refresh flash");
            assert!(failure.contains("flash") && failure.contains("150"), "{failure}");
        } else {
            result.expect("prefix");
        }
    }
}

#[test]
fn a_declared_return_explains_only_its_pixels() {
    let mut check = MotionCheck::new("menu", "travel", 7);
    for (at, left) in [(0, 0), (16, 255), (33, 0)] {
        let pose = image(left, 0);
        check
            .frame(at, &pose, &pose, None, Some(&pose))
            .expect("declared crossing");
    }
    let shown = image(255, 255);
    let reference = image(255, 0);
    let result = check.frame(50, &shown, &shown, None, Some(&reference));
    assert!(result.expect_err("unrelated pop").contains("pop"));
}

#[test]
fn compositing_and_rest_check_each_channel_with_two_levels_of_tolerance() {
    let shown = image(8, 16);
    let mut check = MotionCheck::new("test", "opacity", 2);
    check
        .frame(0, &shown, &image(10, 14), Some(&image(6, 18)), None)
        .expect("tolerance");
    let ui = check.frame(16, &shown, &image(11, 16), None, None);
    assert!(ui.expect_err("compositor drift").contains("compositor-ui"));
    let rest = check.frame(16, &shown, &shown, Some(&image(8, 19)), None);
    assert!(rest.expect_err("rest drift").contains("rest-cold"));
}

/// Boxes, text and a turned box whose background is at `at`, or slides from
/// there to -0.4 in a second, over and over. A tile is narrower or wider
/// than its box, whose corners do not fit in it.
#[cfg(debug_assertions)]
fn backgrounds(at: f32, plays: bool) -> gui::Scenario {
    use gui::motion::{Keyframe, Pose};
    use gui::prelude::*;
    use gui::style::{BackgroundClip, BackgroundImage, Calc, LinearGradient, Stop, StopColor};
    let image = move |width| {
        let stop = |color, at| Stop {
            color: StopColor::Color(color),
            at: Calc::fraction(at),
        };
        let stops = [stop(gui::Color::BLACK, 0.0), stop(gui::Color::hex(0x00ff_0000), 1.0)];
        let mut image = BackgroundImage::new(LinearGradient::new(70.0, stops.into()))
            .size([Calc::fraction(width), Calc::fraction(0.7)]);
        image.position[0] = Calc::fraction(at);
        image
    };
    let slide = move || {
        let to = Pose::default().background_x(Some(-0.4));
        plays.then(|| gui::Animation::new(vec![Keyframe::new(1.0, to)], 1.0, gui::Easing::Linear).infinite())
    };
    let bar = move |width| {
        let bar = gui::div()
            .width(60.5)
            .height(14.0)
            .radius(7.0)
            .background_image(image(width));
        match slide() {
            Some(a) => bar.animation(a),
            None => bar,
        }
    };
    let mut s = gui::Scenario::measuring(
        move || {
            let word = gui::text("Sliding")
                .background_image(image(2.5))
                .background_clip(BackgroundClip::Text);
            let word = match slide() {
                Some(a) => word.animation(a),
                None => word,
            };
            gui::div()
                .background(gui::Color::WHITE)
                .padding(9.25)
                .child(bar(0.4))
                .child(bar(2.5))
                .child(word)
                .child(gui::div().margin_top(20.0).child(bar(0.4).rotate(20.0)))
        },
        90,
        110,
        1.0,
    )
    .expect("window");
    s.play_motion();
    s.settle().expect("first frame");
    s
}

/// A background the render thread slides looks as one painted where it is.
#[cfg(debug_assertions)]
#[test]
fn a_sliding_background_looks_as_a_still_one() {
    let mut s = backgrounds(1.0, true);
    let start = gui::clock::current_nanos();
    let mut check = MotionCheck::new("background", "slide", 17);
    for ms in [0_u16, 125, 500, 875] {
        let at = start.saturating_add(u64::from(ms).saturating_mul(1_000_000));
        s.check_motion_tick(&mut check, at).expect("slide");
        let slid = s.shot(false).expect("sliding");
        let still = backgrounds(1.0 - 1.4 * f32::from(ms) / 1000.0, false)
            .shot(false)
            .expect("still");
        let off = slid.data().iter().zip(still.data()).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(off <= Some(2), "at {ms} ms a channel is {off:?} off");
    }
}
