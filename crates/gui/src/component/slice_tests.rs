//! SLICE (ADR-0037): the gui contracts the slice's select builds on.

use crate::app::Scenario;
use crate::element::{IntoElement, Positioning, deferred, div, text};
use crate::layer::Layer;
use crate::members::Members;
use crate::reactive::Signal;
use crate::styled::Styled;
use crate::{Element, FocusScope};

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 600, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    s
}

fn act(s: &mut Scenario, f: impl FnOnce()) {
    s.act("act", f);
    s.settle().expect("settled");
}

fn index_of(s: &Scenario, name: &str) -> Option<usize> {
    s.last().nodes.iter().position(|n| n.name == Some(name))
}

/// A held layer whose root sleeps (dormant) while closed: its members are
/// kept, it has no stack entry, and woken after another layer opened it
/// paints above that one (its place in the stack is taken as it wakes).
#[test]
fn a_sleeping_layer_woken_after_another_opened_paints_above_it() {
    let open = Signal::new(false);
    let popover = Signal::new(false);
    let list: Members<u32> = Members::new();
    let l = list.clone();
    let mut s = scenario(move || {
        let l = l.clone();
        div()
            .child(
                div().width(100.0).height(20.0).child(deferred(
                    Positioning::At { x: 10.0, y: 10.0 },
                    div()
                        .named("sleeper")
                        .dormant(move || !open.get())
                        .layer(Layer::new().focus_scope(FocusScope::new()))
                        .width(80.0)
                        .height(40.0)
                        .child(div().member(&l, 1_u32).child(text("one")))
                        .child(div().member(&l, 2_u32).child(text("two"))),
                )),
            )
            .child(crate::component::show(
                move || popover.get(),
                || {
                    deferred(
                        Positioning::At { x: 20.0, y: 20.0 },
                        div().named("popover").layer(Layer::new()).width(80.0).height(40.0),
                    )
                },
            ))
            .into_element()
    });
    assert_eq!(list.get(), [1, 2], "asleep, its members are kept");
    assert!(s.open_layers().is_empty(), "asleep, no stack entry");
    act(&mut s, || popover.set(true));
    assert_eq!(s.open_layers().len(), 1);
    act(&mut s, || open.set(true));
    assert_eq!(s.open_layers().len(), 2);
    let (sleeper, pop) = (index_of(&s, "sleeper"), index_of(&s, "popover"));
    assert!(sleeper > pop, "woken last, it paints above: {sleeper:?} over {pop:?}");
    act(&mut s, || open.set(false));
    assert_eq!(s.open_layers().len(), 1, "asleep again, its entry goes");
    assert_eq!(list.get(), [1, 2]);
}

/// A layer whose positioning is a closure is placed where it says as it
/// wakes, with nothing built again.
#[test]
fn a_bound_positioning_places_the_layer_as_it_wakes() {
    let open = Signal::new(false);
    let x = Signal::new(10.0_f32);
    let mut s = scenario(move || {
        div()
            .child(crate::element::deferred_at(
                move || Positioning::At { x: x.get(), y: 10.0 },
                div()
                    .named("layer")
                    .dormant(move || !open.get())
                    .layer(Layer::new())
                    .width(50.0)
                    .height(20.0),
            ))
            .into_element()
    });
    let at = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("layer"))
            .map(|n| n.bounds(crate::inspect::OUTSIDE).x)
    };
    act(&mut s, || open.set(true));
    assert_eq!(at(&s), Some(10.0));
    act(&mut s, || {
        open.set(false);
        x.set(200.0);
    });
    act(&mut s, || open.set(true));
    assert_eq!(at(&s), Some(200.0), "placed where the closure says now");
}

/// A member whose value is a closure follows what it reads, with nothing
/// built again.
#[test]
fn a_bound_member_follows_its_closure() {
    let n = Signal::new(1_u32);
    let list: Members<u32> = Members::new();
    let l = list.clone();
    let mut s = scenario(move || {
        div()
            .child(div().member(&l, move || n.get() * 10).child(text("a")))
            .child(div().member(&l, 5_u32).child(text("b")))
            .into_element()
    });
    assert_eq!(list.get(), [10, 5]);
    act(&mut s, || n.set(2));
    assert_eq!(list.get(), [20, 5], "the binding ran and the list filled again");
}
