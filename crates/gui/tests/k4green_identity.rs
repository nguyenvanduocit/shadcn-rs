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
use gui::{Signal, div, text};

fn id_of(s: &Scenario, name: &str) -> Option<NodeId> {
    s.last().nodes.iter().find(|n| n.name == Some(name)).map(|n| n.id)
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
            let mut d = div().child(div().named("a").size(4.0));
            if more.get() {
                d = d.child(show(move || on.get(), || div().named("shown").size(4.0)));
            }
            d.child(div().named("b").size(4.0)).into_element()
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
