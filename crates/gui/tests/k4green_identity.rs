//! K4GREEN: the two K4a identity findings re-homed from K4a, checked under
//! NodeId (K4e, ADR-0026 "As built (K4e)"):
//! - unkeyed siblings after an `each` keep their ids when a row is
//!   inserted before them (they took their path from their spliced
//!   position under NodePath: A got the path B had);
//! - a control node added as a new child of a re-rendered parent leaves
//!   the unkeyed sibling before it with its id (it switched from `Index(i)`
//!   to a static key once).

use gui::app::Scenario;
use gui::component::{each, show};
use gui::geometry::NodeId;
use gui::prelude::*;
use gui::{Direction, NodeRef, Positioning};
use gui::{Signal, div, text};

#[expect(clippy::expect_used, reason = "a missing named fixture node fails the scenario")]
fn x(s: &Scenario, name: &str) -> f32 {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .expect("named fixture node")
        .bounds(gui::inspect::OUTSIDE)
        .x
}

#[test]
fn owner_issued_reference_across_child_mounts() {
    let present = Signal::new(true);
    let anchor = NodeRef::new();
    let part = NodeRef::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .padding_left(40.0)
                .child(
                    div()
                        .named("owner")
                        .width(100.0)
                        .padding_left(20.0)
                        .child(show(
                            move || present.get(),
                            move || div().key(gui::key_of("v")).node_ref(anchor).size(8.0),
                        ))
                        .child(gui::deferred(
                            Positioning::Over {
                                part,
                                anchor_part: anchor,
                                direction: Direction::Ltr,
                                min_height: 0.0,
                            },
                            div().named("popup").width(100.0).node_ref(part),
                        )),
                )
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .unwrap();
    for (visible, expected) in [(true, 20.0), (false, 0.0), (true, 20.0)] {
        s.act("show value", || present.set(visible));
        s.settle().unwrap();
        assert_eq!(x(&s, "popup") - x(&s, "owner"), expected);
    }
}

#[test]
fn switching_only_the_alignment_reference_schedules_a_frame() {
    let first = NodeRef::new();
    let second = NodeRef::new();
    let part = NodeRef::new();
    let which = Signal::new(first);
    let mut s = Scenario::measuring(
        move || {
            div()
                .padding_left(40.0)
                .child(
                    div()
                        .width(160.0)
                        .child(div().node_ref(first).size(8.0))
                        .child(div().padding_left(20.0).child(div().node_ref(second).size(8.0)))
                        .child(gui::deferred_at(
                            move || Positioning::Over {
                                part,
                                anchor_part: which.get(),
                                direction: Direction::Ltr,
                                min_height: 0.0,
                            },
                            div().width(100.0).node_ref(part).named("popup"),
                        )),
                )
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let old_x = x(&s, "popup");
    s.read(gui::component::take_due);
    s.act("target only", || which.set(second));
    let due = s.read(gui::component::take_due);
    s.settle().unwrap();
    assert_eq!(x(&s, "popup") - old_x, 20.0);
    assert!(due, "switch moved popup only after forcing a frame");
}

fn id_of(s: &Scenario, name: &str) -> Option<NodeId> {
    s.last().nodes.iter().find(|n| n.name == Some(name)).map(|n| n.id)
}

fn alignment(part: NodeRef, anchor_part: NodeRef) -> Positioning {
    Positioning::Over {
        part,
        anchor_part,
        direction: Direction::Ltr,
        min_height: 0.0,
    }
}

#[test]
fn a_panicking_placement_keeps_its_last_origin_and_recovers_on_its_read() {
    let position = Signal::new(Some(14.0));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::deferred_at(
                    move || Positioning::At {
                        x: position.get().expect("position unavailable"),
                        y: 12.0,
                    },
                    div().size(8.0).named("popup"),
                ))
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("initial frame");
    s.act("panic", || position.set(None));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
    s.settle().expect("failed read held");
    assert_eq!(x(&s, "popup"), 14.0);
    s.read(gui::component::take_due);
    s.act("recover", || position.set(Some(34.0)));
    assert!(s.read(gui::component::take_due));
    s.settle().expect("recovered");
    assert_eq!(x(&s, "popup"), 34.0);
}

#[test]
fn duplicate_reference_picks_first_then_follows_entering_carrier_during_exit() {
    let present = Signal::new(true);
    let second = Signal::new(true);
    let anchor = NodeRef::new();
    let part = NodeRef::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .padding_left(40.0)
                .child(
                    div()
                        .width(160.0)
                        .named("owner")
                        .child(show(
                            move || present.get(),
                            move || {
                                div()
                                    .duration_ms(400.0)
                                    .exit_animation(gui::Animation::exit().fade(0.0))
                                    .child(
                                        div()
                                            .size(8.0)
                                            .named("first")
                                            .node_ref(anchor)
                                            .role(gui::Role::Label)
                                            .aria_label("first"),
                                    )
                            },
                        ))
                        .child(show(
                            move || second.get(),
                            move || {
                                div().padding_left(20.0).child(
                                    div()
                                        .size(8.0)
                                        .node_ref(anchor)
                                        .role(gui::Role::Label)
                                        .aria_label("second"),
                                )
                            },
                        ))
                        .child(gui::deferred(
                            alignment(part, anchor),
                            div()
                                .size(20.0)
                                .node_ref(part)
                                .named("popup")
                                .role(gui::Role::Button)
                                .labelled_by(anchor),
                        )),
                )
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("scenario");
    s.play_motion();
    for (shown, entering, offset, label) in [
        (true, true, 0.0, "first"),
        (true, false, 0.0, "first"),
        (false, true, 20.0, "second"),
    ] {
        s.act("change carriers", || {
            present.set(shown);
            second.set(entering);
        });
        s.settle().expect("frame");
        assert!(id_of(&s, "first").is_some(), "the exit is still painted");
        assert_eq!(x(&s, "popup") - x(&s, "owner"), offset);
        let update = gui::access::tree(s.last(), None, 1.0, "window", &mut gui::text::TextSystem::new());
        let id = update
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .expect("target")
            .0;
        let button = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == gui::Role::Button)
            .expect("popup");
        assert_eq!(button.1.labelled_by(), &[id]);
    }
}

#[test]
fn reattaching_layer_part_with_identical_geometry_replaces_memoized_origin() {
    let second = Signal::new(false);
    let anchor = NodeRef::new();
    let part = NodeRef::new();
    let other = NodeRef::new();
    let mut s = Scenario::measuring(
        move || {
            let carrier = move |first| {
                gui::component::dynamic_view(
                    move || second.get(),
                    move |&swapped| div().size(5.0).node_ref(if swapped == first { other } else { part }),
                )
            };
            div()
                .padding_left(60.0)
                .child(
                    div().node_ref(anchor).size(12.0).child(gui::deferred(
                        alignment(part, anchor),
                        div()
                            .named("popup")
                            .width(90.0)
                            .child(carrier(true))
                            .child(div().padding_left(20.0).child(carrier(false))),
                    )),
                )
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("frame");
    let before = x(&s, "popup");
    s.act("reattach", || second.set(true));
    s.settle().expect("frame");
    assert_eq!(before - x(&s, "popup"), 20.0);
}

#[test]
fn open_layer_drops_removed_alignment_anchor_even_when_its_key_returns() {
    let present = Signal::new(true);
    let original = gui::NodeRef::new();
    let mounted = Signal::new(original);
    let part = gui::NodeRef::new();
    let requested = Signal::new(original);
    let part_present = Signal::new(true);
    let key = gui::key_of("alignment");
    let mut s = Scenario::measuring(
        move || {
            div()
                .padding_left(40.0)
                .child(
                    div()
                        .named("trigger")
                        .width(100.0)
                        .padding_left(20.0)
                        .child(show(
                            move || present.get(),
                            move || div().key(key).size(8.0).node_ref(mounted.get()),
                        ))
                        .child(gui::deferred_at(
                            move || gui::Positioning::Over {
                                part,
                                anchor_part: requested.get(),
                                direction: gui::Direction::Ltr,
                                min_height: 0.0,
                            },
                            div().named("popup").width(100.0).padding_left(6.0).child(show(
                                move || part_present.get(),
                                move || div().key(key).node_ref(part).size(8.0),
                            )),
                        )),
                )
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("scenario");
    let mut seed = 71_u32;
    for step in 0..32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let shown = step != 1 && (step < 5 || seed >> 31 != 0);
        let use_fresh = step == 3 || step > 4 && seed & 4 != 0;
        let has_part = step < 5;
        s.act("toggle same-key alignment node", || {
            if shown && !present.get_untracked() {
                mounted.set(gui::NodeRef::new());
            }
            present.set(shown);
            part_present.set(has_part);
            requested.set(if use_fresh { mounted.get_untracked() } else { original });
        });
        s.settle().expect("frame");
        let x = |name| {
            s.last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .expect("placed")
                .bounds(gui::inspect::OUTSIDE)
                .x
        };
        assert_eq!(
            x("popup") - x("trigger"),
            (if shown && (step == 0 || use_fresh) { 20.0 } else { 0.0 }) - if has_part { 6.0 } else { 0.0 },
            "step {step}"
        );
    }
}

#[test]
fn unkeyed_siblings_after_an_each_keep_their_ids_as_a_row_is_inserted() {
    let rows = Signal::new(vec![1_u32, 2]);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(each(move || rows.get(), |r| *r, |r| text(r.key().to_string())))
                .child(div().named("a").size(4.0))
                .child(div().named("b").size(4.0))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let (a, b) = (id_of(&s, "a").expect("a"), id_of(&s, "b").expect("b"));
    for (step, next) in [vec![0_u32, 1, 2], vec![3, 0, 1, 2], vec![2]].into_iter().enumerate() {
        s.act("rows", || rows.set(next));
        s.settle().expect("a frame");
        assert_eq!(id_of(&s, "a"), Some(a), "step {step}: A kept its id");
        assert_eq!(id_of(&s, "b"), Some(b), "step {step}: B kept its id");
    }
}

#[test]
fn a_control_node_added_beside_unkeyed_siblings_leaves_the_one_before_it_alone() {
    let more = Signal::new(false);
    let on = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().named("a").size(4.0))
                .child(show(
                    move || more.get(),
                    move || show(move || on.get(), || div().named("shown").size(4.0)),
                ))
                .child(div().named("b").size(4.0))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let a = id_of(&s, "a").expect("a");
    s.act("add a control node", || more.set(true));
    s.settle().expect("a frame");
    assert!(id_of(&s, "shown").is_some(), "the control node shows its view");
    assert_eq!(id_of(&s, "a"), Some(a), "the sibling before it kept its id");
    s.act("remove it", || more.set(false));
    s.settle().expect("a frame");
    assert_eq!(id_of(&s, "a"), Some(a), "and kept it as it went");
}
