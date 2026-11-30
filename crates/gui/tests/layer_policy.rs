//! D134. A policy edit updates a mounted layer's region.
#![expect(clippy::expect_used, reason = "missing scenario output fails the test")]
use gui::prelude::*;
use gui::{Dismiss, DismissPolicy, FocusHandle, Layer, Positioning, Scenario, Signal, deferred, div};

fn scene(mode: Signal<u8>, focus: FocusHandle, calls: Signal<u32>, siblings: usize) -> Scenario {
    Scenario::measuring(
        move || {
            let mut root = div();
            for _ in 0..siblings {
                root = root.child(div().height(1.0));
            }
            root.child(gui::component::once::component(move || {
                let policy = move || {
                    let value = mode.get();
                    assert_ne!(value, 2, "policy panic");
                    Layer::new()
                        .modal(value == 1)
                        .dismiss(DismissPolicy::NONE.escape(value == 1))
                        .on_dismiss(move |_| {
                            calls.update(|v| *v = v.saturating_add(1));
                            Dismiss::Veto
                        })
                };
                deferred(
                    Positioning::Fill,
                    div()
                        .role(gui::Role::Dialog)
                        .named("region")
                        .layer(policy)
                        .child(div().track_focus(focus)),
                )
            }))
            .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario")
}

fn modal(s: &Scenario) -> bool {
    gui::access::tree(s.last(), None, 1.0, "test", &mut gui::text::TextSystem::new())
        .nodes
        .iter()
        .find(|(_, n)| n.role() == gui::Role::Dialog)
        .expect("dialog")
        .1
        .is_modal()
}

#[test]
fn classes_8_10_11_four_policy_edits() {
    let (mode, focus, calls) = (Signal::new(0), FocusHandle::new(), Signal::new(0));
    let mut s = scene(mode, focus, calls, 3);
    s.check_cold(true);
    s.frame("open").expect("frame");
    s.act("focus", || focus.focus());
    s.frame("focused").expect("frame");
    let region = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("region"))
            .expect("region")
            .id
    };
    let id = region(&s);
    let layers = s.open_layers();
    let before = gui::component::stats();
    let mut bindings = 0;
    for value in [1, 0, 1, 0] {
        s.act("policy", || mode.set(value));
        bindings += s.frame("toggle").expect("frame").bindings;
        assert_eq!(region(&s), id);
        assert_eq!(s.open_layers(), layers);
        assert!(s.read(|| focus.is_focused()));
        assert_eq!(modal(&s), value == 1);
        let n = s.read(|| calls.get());
        s.press(gui::NamedKey::Escape, gui::Modifiers::default());
        assert_eq!(s.read(|| calls.get()), n + u32::from(value));
    }
    let after = gui::component::stats();
    let setups = after.setups - before.setups;
    let unmounts = after.unmounts - before.unmounts;
    assert_eq!((setups, unmounts, bindings), (0, 0, 4));
    println!("LAYER_POLICY-MEASURE four-flips: setups {setups} unmounts {unmounts} bindings {bindings}");
}

#[test]
fn class_1_panic_holds_policy_and_recovers() {
    let mode = Signal::new(1);
    let mut s = scene(mode, FocusHandle::new(), Signal::new(0), 0);
    s.frame("open").expect("frame");
    s.act("fail", || mode.set(2));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.frame("failed").map(|_| ()))).is_err());
    s.frame("held").expect("frame");
    assert!(modal(&s));
    s.act("recover", || mode.set(0));
    s.frame("recovered").expect("frame");
    assert!(!modal(&s));
}

#[test]
fn class_19_disposed_policy_owner_cannot_be_called() {
    let owner = gui::reactive::Scope::new();
    let wake = Signal::new(false);
    let region = owner.run(|| {
        let local = Signal::new(true);
        div()
            .layer(move || Layer::new().modal(wake.get() | local.get()))
            .into_element()
    });
    let mut s = Scenario::measuring(
        move || div().child(deferred(Positioning::Fill, region.clone())).into_element(),
        100,
        100,
        1.0,
    )
    .expect("scenario");
    s.frame("open").expect("frame");
    assert_eq!(s.open_layers().len(), 1);
    s.act("dispose", || {
        owner.dispose();
        wake.set(true);
    });
    s.frame("gone").expect("frame");
    assert!(s.open_layers().is_empty());
}

#[test]
fn programmatic_dismiss_follows_the_current_handle_and_callback() {
    let old = gui::LayerHandle::new();
    let new = gui::LayerHandle::new();
    let toggle = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(deferred(
                    Positioning::Fill,
                    div().layer(move || {
                        let changed = toggle.get();
                        Layer::new()
                            .handle(if changed { new } else { old })
                            .on_dismiss(move |_| if changed { Dismiss::Close } else { Dismiss::Veto })
                    }),
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("scenario");
    for changed in [false, true, false] {
        s.act("swap handle", || toggle.set(changed));
        s.frame("settled").expect("frame");
        s.act("dismiss", || {
            assert_eq!(old.dismiss(), (!changed).then_some(Dismiss::Veto));
            assert_eq!(new.dismiss(), changed.then_some(Dismiss::Close));
        });
    }
}

#[test]
fn class_13_only_region_and_crossed_roots_change() {
    for (siblings, earlier) in [(4, 0), (4, 8), (1024, 0), (1024, 8)] {
        let mode = Signal::new(false);
        let mut s = Scenario::measuring(
            move || {
                let mut page = div().role(gui::Role::Group);
                for _ in 0..siblings {
                    page = page.child(div().height(1.0));
                }
                for _ in 0..earlier {
                    page = page.child(deferred(Positioning::Fill, div().role(gui::Role::Group)));
                }
                page.child(deferred(
                    Positioning::Fill,
                    div()
                        .role(gui::Role::Dialog)
                        .layer(move || Layer::new().modal(mode.get())),
                ))
                .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        let mut access = gui::access::Accessibility::default();
        let mut text = gui::text::TextSystem::new();
        s.frame("open").expect("frame");
        access.update(s.last(), None, 1.0, "test", &mut text);
        for modal in [true, false] {
            s.act("modal", || mode.set(modal));
            assert!(s.frame("changed").expect("frame").visits.placed <= 2);
            let update = access.update(s.last(), None, 1.0, "test", &mut text);
            assert_eq!(update.nodes.len(), earlier + 2);
            assert_eq!(access.stats().visited, earlier + 2);
            assert_eq!(
                update
                    .nodes
                    .iter()
                    .filter(|(_, n)| n.role() == gui::Role::Dialog && n.is_modal() == modal)
                    .count(),
                1
            );
            assert_eq!(
                update
                    .nodes
                    .iter()
                    .filter(|(_, n)| n.role() == gui::Role::Group && n.is_hidden() == modal)
                    .count(),
                earlier + 1
            );
        }
    }
}

fn compositor_wheel(initial: bool, toggle: bool) -> bool {
    let modal = Signal::new(initial);
    let scroll = gui::ScrollHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .width(200.)
                        .height(100.)
                        .track_scroll(&scroll)
                        .overflow_y(gui::Overflow::Scroll)
                        .child(div().height(1000.)),
                )
                .child(deferred(
                    Positioning::At { x: 500., y: 400. },
                    div()
                        .size(30.)
                        .layer(move || Layer::new().modal(modal.get()).dismiss(DismissPolicy::NONE)),
                ))
                .into_element()
        },
        800,
        600,
        1.,
    )
    .expect("scenario");
    s.settle().expect("mounted");
    if toggle {
        s.act("toggle", || modal.set(!initial));
        s.settle().expect("updated");
    }
    s.hover(50., 80.);
    s.wheel(40.)
}

#[test]
fn compositor_wheel_blocks_after_modal_on() {
    assert!(!compositor_wheel(false, true));
}

#[test]
fn compositor_wheel_resumes_after_modal_off() {
    assert!(compositor_wheel(true, true));
}

#[test]
fn compositor_wheel_blocks_under_mounted_modal() {
    assert!(!compositor_wheel(true, false));
}

#[test]
fn cold_holds_a_policy_that_panicked_before_its_first_value() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let observe = calls.clone();
    let mut s = Scenario::measuring(
        move || {
            let calls = observe.clone();
            div()
                .child(deferred(
                    Positioning::Fill,
                    div().layer(move || {
                        calls.set(calls.get().saturating_add(1));
                        assert!(calls.get() == 0, "first policy read");
                        Layer::new()
                    }),
                ))
                .into_element()
        },
        100,
        100,
        1.,
    )
    .expect("scenario");
    s.check_cold(true);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
    s.settle().expect("held");
    assert_eq!(calls.get(), 1);
    assert!(s.open_layers().is_empty());
}
