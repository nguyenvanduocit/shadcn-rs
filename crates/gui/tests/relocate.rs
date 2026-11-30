//! D130. Moving a mounted panel changes its geometry and layer membership.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Positioning, Scenario, Signal, deferred_at, div};

#[expect(clippy::expect_used, reason = "a missing frame or panel fails the scenario")]
fn nested_panel(inline_depth: usize, outer_layer: bool, bound: bool) {
    let floating = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            let panel = div().named("panel").size(10.0);
            let mut child = if bound {
                deferred_at(move || mode(floating), panel).into_element()
            } else {
                gui::deferred(Positioning::InFlow, panel).into_element()
            };
            for _ in 0..inline_depth {
                child = gui::deferred(Positioning::InFlow, child).into_element();
            }
            if outer_layer {
                child = gui::deferred(Positioning::Fill, child).into_element();
            }
            div().child(child).into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    let mut id = None;
    for up in [false, true, false] {
        s.act("flip", || floating.set(up));
        s.frame("panel").expect("frame");
        let count = usize::from(outer_layer).saturating_add(usize::from(bound && up));
        assert_eq!(s.last().layers.len(), count);
        let mut panels = s.last().nodes.iter().filter(|n| n.name == Some("panel"));
        let panel = panels.next().expect("mounted panel");
        assert!(panels.next().is_none());
        assert_eq!(panel.layer, count);
        assert_eq!(*id.get_or_insert(panel.id), panel.id);
    }
}

#[test]
fn inline_wrapper_preserves_a_direct_deferred_child() {
    nested_panel(1, false, true);
}

#[test]
fn inline_inside_inline_occupies_one_slot() {
    nested_panel(4, false, false);
}

#[test]
fn layer_inside_inline_inside_layer_keeps_its_panel() {
    nested_panel(2, true, true);
}

#[expect(clippy::expect_used, reason = "a missing frame fails the measurement")]
fn flip_writes(siblings: usize) -> (u64, u64) {
    let floating = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::column(|c| {
                for _ in 0..siblings {
                    c.hug(div().height(1.0));
                }
                c.hug(deferred_at(move || mode(floating), div().height(2.0)));
            })
            .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.frame("inline").expect("frame");
    s.act("lift", || floating.set(true));
    let lift = s.frame("floating").expect("frame").visits.placed;
    s.act("dock", || floating.set(false));
    (lift, s.frame("inline").expect("frame").visits.placed)
}

#[test]
fn flip_preserves_sibling_writes() {
    let counts = [4, 64, 1024].map(flip_writes);
    let [small, medium, large] = counts;
    assert_eq!(small, medium);
    assert_eq!(small, large);
    println!(
        "RELOCATE-MEASURE sibling-writes: lift_writes {} dock_writes {}",
        large.0, large.1
    );
}

fn mode(floating: Signal<bool>) -> Positioning {
    if floating.get() {
        Positioning::Fill
    } else {
        Positioning::InFlow
    }
}

#[test]
fn class_10_inline_subscription_lifts_panel_and_reflows_sibling() {
    let floating = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::column(|c| {
                c.hug(deferred_at(move || mode(floating), div().height(25.0)));
                c.hug(div().named("after").height(5.0));
            })
            .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("scenario");
    s.frame("inline").expect("frame");
    assert!(s.last().layers.is_empty());
    for up in [true, false, true] {
        s.read(gui::component::take_due);
        s.act("mode", || floating.set(up));
        assert!(
            s.read(gui::component::take_due),
            "the mode read schedules its own frame"
        );
        s.frame("flip").expect("frame");
        assert_eq!(s.last().layers.len(), usize::from(up));
        let sibling = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some("after"))
            .expect("sibling");
        assert_eq!(sibling.bounds(gui::inspect::OUTSIDE).y, if up { 0.0 } else { 25.0 });
    }
}

#[test]
fn class_8_same_focused_node_across_four_flips() {
    let floating = Signal::new(false);
    let focus = gui::FocusHandle::new();
    let reference = gui::NodeRef::new();
    let scroll = gui::ScrollHandle::new();
    let dismissals = Signal::new(0_u32);
    let mut s =
        Scenario::measuring(
            move || {
                div()
                    .child(component(move || {
                        deferred_at(
                            move || mode(floating),
                            div()
                                .named("panel")
                                .size(20.0)
                                .layer(gui::Layer::new().focus_scope(gui::FocusScope::trapped()).on_dismiss(
                                    move |_| {
                                        dismissals.update(|n| *n = n.saturating_add(1));
                                        gui::Dismiss::Veto
                                    },
                                ))
                                .track_scroll(&scroll)
                                .overflow_y(gui::Overflow::Scroll)
                                .child(
                                    div()
                                        .height(500.0)
                                        .track_focus(focus)
                                        .node_ref(reference)
                                        .role(gui::Role::Label)
                                        .aria_label("carrier"),
                                ),
                        )
                    }))
                    .child(div().role(gui::Role::Button).labelled_by(reference))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("scenario");
    s.frame("first").expect("frame");
    let panel = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("panel"))
            .expect("panel")
            .id
    };
    let id = panel(&s);
    let target = |s: &Scenario| {
        let tree = gui::access::tree(s.last(), None, 1.0, "window", &mut gui::text::TextSystem::new());
        let carrier = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("carrier"))
            .expect("carrier")
            .0;
        let button = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == gui::Role::Button)
            .expect("button");
        assert_eq!(button.1.labelled_by(), &[carrier]);
        carrier
    };
    let access_id = target(&s);
    s.act("focus", || focus.focus());
    s.frame("focused").expect("frame");
    s.act("scroll", || scroll.scroll_to((0.0, 7.0)));
    s.frame("scrolled").expect("frame");
    for up in [true, false, true, false] {
        s.act("mode", || floating.set(up));
        s.frame("flip").expect("frame");
        assert_eq!(panel(&s), id);
        assert_eq!(target(&s), access_id);
        assert_eq!(s.last().layers.len(), usize::from(up));
        assert_eq!(s.open_layers().len(), usize::from(up));
        assert_eq!(s.read(|| scroll.offset().1), 7.0);
        assert_eq!(s.read(|| dismissals.get()), 0);
        s.act("check focus", || assert!(focus.is_focused()));
    }
}

#[test]
fn class_7_controls_inside_layer_and_hidden_ancestor() {
    let floating = Signal::new(false);
    let hidden = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .display(move || {
                            if hidden.get() {
                                gui::Display::None
                            } else {
                                gui::Display::Block
                            }
                        })
                        .child(gui::deferred(
                            Positioning::Fill,
                            div().child(gui::component::show(
                                || true,
                                move || {
                                    gui::component::each(
                                        || vec![1_u32],
                                        |v| *v,
                                        move |_| {
                                            gui::component::dynamic_view(
                                                || true,
                                                move |_| {
                                                    component(move || {
                                                        deferred_at(
                                                            move || mode(floating),
                                                            div().child(deferred_at(
                                                                || Positioning::Fill,
                                                                div().size(5.0),
                                                            )),
                                                        )
                                                    })
                                                },
                                            )
                                        },
                                    )
                                },
                            )),
                        )),
                )
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("scenario");
    for (hide, up, count) in [(false, false, 2), (false, true, 3), (true, false, 0), (false, false, 2)] {
        s.act("edit", || {
            hidden.set(hide);
            floating.set(up);
        });
        s.frame("nested flip").expect("frame");
        assert_eq!(s.last().layers.len(), count);
    }
}
