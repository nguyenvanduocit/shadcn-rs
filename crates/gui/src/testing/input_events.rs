use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;

use crate::app::Scenario;
use crate::events::{Modifiers, NamedKey};
use crate::styled::Styled;
use crate::window::Input;
use crate::{FocusHandle, div};

fn scenario(build: impl FnOnce() -> crate::Div + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(build, 120, 100, 1.0).expect("scenario");
    s.settle().expect("first frame");
    s
}

#[test]
fn input_events_reentry_moves_focus_and_next_release_uses_that_focus() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let (first, second) = (FocusHandle::new(), FocusHandle::new());
    let (a, b, parent) = (hits.clone(), hits.clone(), hits.clone());
    let mut s = scenario(move || {
        div()
            .on_key_up(move |_| {
                parent.borrow_mut().push("parent");
                false
            })
            .child(div().track_focus(first).on_key_up(move |_| {
                a.borrow_mut().push("first");
                second.focus();
                false
            }))
            .child(div().track_focus(second).on_key_up(move |_| {
                b.borrow_mut().push("second");
                false
            }))
    });
    s.act("focus first", move || first.focus());
    for key in [NamedKey::F1, NamedKey::F2] {
        s.press(key, Modifiers::default());
    }
    for key in [NamedKey::F1, NamedKey::F2] {
        s.key_up(key);
        s.settle().expect("after release");
    }
    assert_eq!(&*hits.borrow(), &["first", "parent", "second", "parent"]);
}

#[test]
fn input_events_disposal_during_release_skips_removed_ancestors() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let (child, branch, root) = (hits.clone(), hits.clone(), hits.clone());
    let remove = Rc::new(Cell::new(None));
    let signal = remove.clone();
    let focus = FocusHandle::new();
    let mut s = scenario(move || {
        let live = crate::Signal::new(true);
        signal.set(Some(live));
        div()
            .on_key_up(move |_| {
                root.borrow_mut().push("root");
                false
            })
            .child(crate::component::show(
                move || live.get(),
                move || {
                    let (child, branch) = (child.clone(), branch.clone());
                    div()
                        .on_key_up(move |_| {
                            branch.borrow_mut().push("removed");
                            false
                        })
                        .child(div().track_focus(focus).on_key_up(move |_| {
                            child.borrow_mut().push("child");
                            live.set(false);
                            false
                        }))
                },
            ))
    });
    s.act("focus child", move || focus.focus());
    s.press(NamedKey::F1, Modifiers::default());
    s.key_up(NamedKey::F1);
    s.settle().expect("after unmount");
    let live = remove.get().expect("branch signal");
    assert!(!s.read(move || live.get()));
    assert_eq!(&*hits.borrow(), &["child", "root"]);
}

#[test]
fn input_events_blur_releases_in_press_order_and_drops_late_events() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let received = hits.clone();
    let mut s = scenario(move || {
        div().on_key_up(move |ev| {
            received.borrow_mut().push(ev.key.clone());
            false
        })
    });
    for key in [NamedKey::F2, NamedKey::F1] {
        s.press(key, Modifiers::default());
    }
    s.send(Input::Blur);
    s.key_up(NamedKey::F2);
    s.send(Input::Blur);
    s.settle().expect("after blur");
    assert_eq!(
        &*hits.borrow(),
        &[crate::Key::Named(NamedKey::F2), crate::Key::Named(NamedKey::F1)]
    );
}

#[test]
fn input_events_panicking_blur_release_does_not_lose_other_releases() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let received = hits.clone();
    let mut s = scenario(move || {
        div().on_key_up(move |ev| {
            received.borrow_mut().push(ev.key.clone());
            if ev.is(NamedKey::F1) {
                panic_any("injected key-up failure");
            }
            false
        })
    });
    for key in [NamedKey::F1, NamedKey::F2] {
        s.press(key, Modifiers::default());
    }
    assert!(catch_unwind(AssertUnwindSafe(|| s.send(Input::Blur))).is_err());
    s.key_up(NamedKey::F1);
    s.key_up(NamedKey::F2);
    s.settle().expect("after fault");
    assert_eq!(
        &*hits.borrow(),
        &[crate::Key::Named(NamedKey::F1), crate::Key::Named(NamedKey::F2)]
    );
}

#[test]
fn input_events_modified_wheel_and_click_pass_through_real_routing() {
    let handle = crate::ScrollHandle::new();
    let wheel = Rc::new(RefCell::new(Vec::new()));
    let click = Rc::new(RefCell::new(Vec::new()));
    let (wheeled, clicked, scroll) = (wheel.clone(), click.clone(), handle);
    let mut s = scenario(move || {
        div()
            .size(90.0)
            .overflow_y(crate::style::Overflow::Scroll)
            .track_scroll(&scroll)
            .child(
                div()
                    .width(90.0)
                    .height(400.0)
                    .on_wheel(move |ev| {
                        wheeled.borrow_mut().push((ev.x, ev.y, ev.modifiers));
                        ev.modifiers.control || ev.modifiers.command
                    })
                    .on_click(move |ev| clicked.borrow_mut().push(ev.modifiers)),
            )
    });
    let ctrl = Modifiers::default().control(true);
    let shift = Modifiers::default().shift(true);
    // Not Control: a press with it is a right click on macOS.
    let command = Modifiers::default().command(true);
    s.hover(24.0, 31.0);
    s.wheel_with(30.0, ctrl);
    s.settle().expect("after zoom");
    assert_eq!(handle.offset(), (0.0, 0.0));
    s.wheel(30.0);
    s.settle().expect("after scroll");
    assert_eq!(handle.offset(), (0.0, 30.0));
    assert_eq!(
        &*wheel.borrow(),
        &[(24.0, 31.0, ctrl), (24.0, 31.0, Modifiers::default())]
    );
    s.send(Input::Modifiers(command));
    s.click_with(24.0, 31.0, shift);
    s.click(24.0, 31.0);
    s.settle().expect("after clicks");
    assert_eq!(&*click.borrow(), &[shift, command]);
}

#[test]
fn input_events_hold_marks_only_repeats_and_releases_without_text() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let (downs, ups) = (hits.clone(), hits.clone());
    let mut s = scenario(move || {
        div()
            .on_key_down(move |ev| {
                downs.borrow_mut().push((false, ev.repeat, ev.text.clone()));
                true
            })
            .on_key_up(move |ev| {
                ups.borrow_mut().push((true, ev.repeat, ev.text.clone()));
                true
            })
    });
    s.hold(NamedKey::Space, 2);
    s.settle().expect("after hold");
    assert_eq!(
        &*hits.borrow(),
        &[
            (false, false, None),
            (false, true, None),
            (false, true, None),
            (true, false, None)
        ]
    );
}

#[test]
fn input_events_r2_hold_releases_and_restores_modifiers_on_repeat_panic() {
    let ups = Rc::new(RefCell::new(Vec::new()));
    let downs = Rc::new(Cell::new(0_u32));
    let (released, pressed) = (ups.clone(), downs.clone());
    let mut s = scenario(move || {
        div()
            .on_key_down(move |ev| {
                pressed.set(pressed.get().saturating_add(1));
                if ev.repeat {
                    panic_any("repeat handler");
                }
                true
            })
            .on_key_up(move |ev| {
                released.borrow_mut().push(ev.modifiers);
                panic_any("release handler");
            })
    });
    let held = Modifiers::default().command(true);
    s.send(Input::Modifiers(held));
    let fault = catch_unwind(AssertUnwindSafe(|| s.hold(NamedKey::F1, 3))).expect_err("repeat panics");
    assert_eq!(fault.downcast_ref::<&str>(), Some(&"repeat handler"));
    assert_eq!(&*ups.borrow(), &[held], "release precedes the return of the panic");
    assert_eq!(s.pipeline.input_state.modifiers(), held);
    assert_eq!(downs.get(), 2, "a failing repeat ends the hold");
    s.send(Input::Blur);
    assert_eq!(&*ups.borrow(), &[held], "blur cannot release the same press again");
    s.settle().expect("after unwind");
}

#[test]
fn input_events_r2_modified_helpers_restore_state_after_handlers_panic() {
    let mut s = scenario(|| {
        div()
            .size(90.0)
            .on_mouse_down(|_| panic_any("down"))
            .on_wheel(|_| panic_any("wheel"))
            .on_key_down(|_| panic_any("press"))
    });
    let original = Modifiers::default().alt(true);
    let supplied = Modifiers::default().shift(true);
    s.send(Input::Modifiers(original));
    assert!(catch_unwind(AssertUnwindSafe(|| s.click_with(10.0, 10.0, supplied))).is_err());
    assert_eq!(s.pipeline.input_state.modifiers(), original);
    assert!(catch_unwind(AssertUnwindSafe(|| s.wheel_with(10.0, supplied))).is_err());
    assert_eq!(s.pipeline.input_state.modifiers(), original);
    assert!(catch_unwind(AssertUnwindSafe(|| s.press(NamedKey::F1, supplied))).is_err());
    assert_eq!(s.pipeline.input_state.modifiers(), original);
    s.settle().expect("after unwind");
}

#[test]
fn input_events_r2_wheel_bubbles_past_nested_scrollers_before_default_scroll() {
    use crate::testing::{Rng, run_seeded};

    run_seeded(2, &[], |seed| check_wheel_path(&mut Rng::new(seed)));
}

fn check_wheel_path(rng: &mut crate::testing::Rng) {
    for ui_only in [true, false] {
        let handle = crate::ScrollHandle::new();
        let modifiers = Rc::new(RefCell::new(Vec::new()));
        let output = modifiers.clone();
        let mut s = scenario(move || {
            div()
                .on_wheel(move |ev| {
                    output.borrow_mut().push(ev.modifiers);
                    ev.modifiers.control || ev.modifiers.command
                })
                .child(
                    div().size(90.0).overflow_y(crate::style::Overflow::Scroll).child(
                        div()
                            .width(90.0)
                            .height(120.0)
                            .overflow_y(crate::style::Overflow::Scroll)
                            .track_scroll(&handle)
                            .child(div().size(400.0)),
                    ),
                )
        });
        s.hover(10.0, 10.0);
        let mut expected_offset = 0.0;
        let mut expected_modifiers = Vec::new();
        for control in [true, false] {
            let chord = Modifiers::default().control(control).command(!control);
            if ui_only {
                s.send(Input::Modifiers(chord));
                s.send(Input::Wheel { dx: 0.0, dy: 30.0 });
            } else {
                s.wheel_with(30.0, chord);
            }
            s.settle().expect("after zoom");
            assert_eq!(handle.offset(), (0.0, 0.0), "UI-only route {ui_only}");
            expected_modifiers.push(chord);
        }
        for step in 0..12 {
            let chord = match rng.below(3) {
                0 => Modifiers::default(),
                1 => Modifiers::default().control(true),
                _ => Modifiers::default().command(true),
            };
            let dy = if rng.below(2) == 0 { 4.0 } else { 10.0 };
            if ui_only {
                s.send(Input::Modifiers(chord));
                s.send(Input::Wheel { dx: 0.0, dy });
            } else {
                s.wheel_with(dy, chord);
            }
            s.settle().expect("after generated wheel");
            expected_modifiers.push(chord);
            if !chord.control && !chord.command {
                expected_offset += dy;
            }
            assert_eq!(
                handle.offset(),
                (0.0, expected_offset),
                "step {step}, UI-only route {ui_only}"
            );
            assert_eq!(&*modifiers.borrow(), &expected_modifiers);
        }
    }
}

#[test]
fn input_events_r2_plain_wheel_without_handlers_stays_on_compositor() {
    let handle = crate::ScrollHandle::new();
    let mut s = scenario(move || {
        div()
            .size(90.0)
            .overflow_y(crate::style::Overflow::Scroll)
            .track_scroll(&handle)
            .child(div().height(400.0))
    });
    assert!(s.compositor_wheel((10.0, 10.0), (0.0, 30.0), 0.0));
    s.settle().expect("after scroll");
    assert_eq!(handle.offset(), (0.0, 30.0));
}

#[test]
fn input_events_window_keys_walk_only_listeners_and_respect_the_modal_floor() {
    for count in [0, 512] {
        let hits = Rc::new(RefCell::new(Vec::new()));
        let (outside, inside) = (hits.clone(), hits.clone());
        let modal = crate::Signal::new(false);
        let mut s = scenario(move || {
            div()
                .children((0..count).map(|_| div()))
                .child(div().on_window_key(move |_| {
                    outside.borrow_mut().push("outside");
                    false
                }))
                .child(crate::component::show(
                    move || modal.get(),
                    move || {
                        let inside = inside.clone();
                        crate::deferred(
                            crate::Positioning::Fill,
                            div().layer(crate::Layer::new().modal(true)).on_window_key(move |_| {
                                inside.borrow_mut().push("inside");
                                true
                            }),
                        )
                    },
                ))
        });
        for (open, expected, visits) in [(false, "outside", 1), (true, "inside", 2), (false, "outside", 1)] {
            s.act("toggle modal", move || modal.set(open));
            s.settle().expect("after modal change");
            let before = s.pipeline.input_state.window_key_visits;
            s.press(NamedKey::F1, Modifiers::default());
            assert_eq!(s.pipeline.input_state.window_key_visits.saturating_sub(before), visits);
            assert_eq!(&*hits.borrow(), &[expected]);
            hits.borrow_mut().clear();
        }
    }
}

#[test]
fn input_events_replay_releases_the_pressed_logical_key_after_shift_changes() {
    use crate::compositor::input_log::{Event, Header, InputLog, Platform, Routed, Router, Stamped};
    use crate::events::Key;
    use winit::event::DeviceId;
    use winit::keyboard::{KeyCode, PhysicalKey};

    let mut pairing = crate::window::NativeKeyPairs::default();
    let device = DeviceId::dummy();
    let shift = Modifiers::default().shift(true);
    let press = |key| Event::Key {
        key,
        text: None,
        repeat: false,
    };
    let events = [
        (None, Event::Modifiers(shift)),
        (Some(KeyCode::ShiftLeft), press(Key::Named(NamedKey::Shift))),
        (Some(KeyCode::KeyA), press(Key::Character("A".into()))),
        (None, Event::Modifiers(Modifiers::default())),
        (
            Some(KeyCode::ShiftLeft),
            Event::KeyUp {
                key: Key::Named(NamedKey::Shift),
            },
        ),
        (
            Some(KeyCode::KeyA),
            Event::KeyUp {
                key: Key::Character("a".into()),
            },
        ),
    ];
    let log = InputLog {
        header: Header {
            platform: Platform::Other,
            size: (120, 100),
            scale: 1.0,
            source: "key pairing".to_owned(),
        },
        events: events
            .into_iter()
            .map(|(code, mut event)| {
                if let Some(code) = code {
                    pairing.pair((device, PhysicalKey::Code(code)), &mut event);
                }
                Stamped { at: 0.0, event }
            })
            .collect(),
        observed: Vec::new(),
        field: None,
    };
    let hits = Rc::new(RefCell::new(Vec::new()));
    let released = hits.clone();
    let mut s = scenario(move || {
        div().on_key_up(move |ev| {
            released.borrow_mut().push((ev.key.clone(), ev.modifiers));
            true
        })
    });
    let mut router = Router::default();
    for event in InputLog::parse(&log.write()).expect("key log").events {
        if let Routed::Ui(input) = router.route(event.event) {
            s.send(input);
        }
    }
    s.settle().expect("after replay");
    assert_eq!(
        &*hits.borrow(),
        &[
            (Key::Named(NamedKey::Shift), Modifiers::default()),
            (Key::Character("A".into()), Modifiers::default()),
        ]
    );
}
