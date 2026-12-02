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

fn image(left: u8, right: u8) -> Pixels {
    Pixels::from_vec(2, 1, vec![left, left, left, 255, right, right, right, 255]).expect("pixels")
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
        let error = s
            .check_motion_tick(&mut check, 200_000_000)
            .expect_err("engine issue 285");
        assert!(error.contains("previous-commit-ui"), "{error}");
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
