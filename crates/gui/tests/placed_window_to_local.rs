//! `Placed::window_to_local` and `Placed::contains_window` (SCALE-HIT-FOLLOW): the
//! inverse of the paint transform of a placed node, exact for scale, flip and
//! turn, and the containment built on it (the shape painted, not its enclosure).

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::component::show;
use gui::prelude::*;
use gui::{Div, Placed, Signal, div};

/// A 100 x 100 node at (40, 30), inside a wrapper of the same box transformed
/// by `transform` about its top left, and its `Placed`.
fn placed(
    transform: impl Fn(Div) -> Div + Clone + 'static,
    present: Signal<bool>,
) -> (Scenario, Rc<Cell<Option<Placed>>>) {
    let got: Rc<Cell<Option<Placed>>> = Rc::default();
    let sink = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let sink = Rc::clone(&sink);
            let transform = transform.clone();
            div().size(240.0).padding_left(40.0).padding_top(30.0).child(show(
                move || present.get(),
                move || {
                    let sink = Rc::clone(&sink);
                    transform(div().size(100.0).origin(gui::Origin::At([gui::Calc::px(0.0); 2])))
                        .on_measured(move |p| sink.set(Some(*p)))
                },
            ))
        },
        300,
        300,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("settled");
    (s, got)
}

fn near(got: Option<[f32; 2]>, want: [f32; 2]) {
    let got = got.expect("a point");
    assert!(
        (got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3,
        "{got:?} is not {want:?}"
    );
}

#[test]
fn the_inverse_of_a_scale_a_flip_and_a_turn_is_exact() {
    let on = Signal::new(true);
    // Scaled by a half about (40, 30): window (65, 55) is 25 right of and below the corner, 50 in layout.
    let (mut s, p) = placed(|d| d.scale(0.5), on);
    let p = p.get().expect("placed");
    near(s.read(|| p.window_to_local((65.0, 55.0))), [90.0, 80.0]);
    // Unscaled: the identity.
    let (mut s, p) = placed(|d| d, on);
    let p = p.get().expect("placed");
    near(s.read(|| p.window_to_local((65.0, 55.0))), [65.0, 55.0]);
    // Reflected through the corner: 20 left of it and 20 below is 20 right and 20 above in layout.
    let (mut s, p) = placed(|d| d.scale(-1.0), on);
    let p = p.get().expect("placed");
    near(s.read(|| p.window_to_local((20.0, 50.0))), [60.0, 10.0]);
    // Turned a quarter: window (20, 40) is (-20, 10) from the corner, (10, 20) in layout.
    let (mut s, p) = placed(|d| d.rotate(90.0), on);
    let p = p.get().expect("placed");
    near(s.read(|| p.window_to_local((20.0, 40.0))), [50.0, 50.0]);
    // Turned a half: window (20, 10) is (-20, -20) from the corner, (20, 20) in layout.
    let (mut s, p) = placed(|d| d.rotate(180.0), on);
    let p = p.get().expect("placed");
    near(s.read(|| p.window_to_local((20.0, 10.0))), [60.0, 50.0]);
}

#[test]
fn contains_window_is_the_painted_shape_with_the_edges_of_bounds() {
    let on = Signal::new(true);
    let (mut s, p) = placed(|d| d.scale(0.5), on);
    let p = p.get().expect("placed");
    // Painted at (40..90, 30..80): left and top edges in, right and bottom out.
    assert!(s.read(|| p.contains_window((40.0, 30.0))));
    assert!(s.read(|| p.contains_window((89.9, 79.9))));
    assert!(!s.read(|| p.contains_window((90.0, 50.0))));
    assert!(!s.read(|| p.contains_window((60.0, 80.0))));
    assert!(!s.read(|| p.contains_window((39.9, 50.0))));
    // Turned 45 degrees: a diamond with its centre at (40, 100.7); a corner of its enclosure is off it.
    let (mut s, p) = placed(|d| d.rotate(45.0), on);
    let p = p.get().expect("placed");
    assert!(s.read(|| p.contains_window((40.0, 100.0))));
    assert!(!s.read(|| p.contains_window((100.0, 40.0))));
}

#[test]
fn a_node_that_retired_or_is_flattened_maps_nowhere() {
    let on = Signal::new(true);
    let (mut s, p) = placed(|d| d, on);
    let p = p.get().expect("placed");
    assert!(s.read(|| p.window_to_local((50.0, 50.0))).is_some());
    s.act("retire", || on.set(false));
    s.settle().expect("settled");
    assert_eq!(s.read(|| p.window_to_local((50.0, 50.0))), None);
    assert!(!s.read(|| p.contains_window((50.0, 50.0))));
    // A scale of 0 flattens it: no point maps back.
    let on = Signal::new(true);
    let (mut s, p) = placed(|d| d.scale(0.0), on);
    let p = p.get().expect("placed");
    assert_eq!(s.read(|| p.window_to_local((40.0, 30.0))), None);
    assert!(!s.read(|| p.contains_window((40.0, 30.0))));
}
