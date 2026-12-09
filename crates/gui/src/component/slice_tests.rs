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

fn paint_position(s: &Scenario, name: &str) -> usize {
    s.last()
        .walk()
        .position(|n| n.name == Some(name))
        .expect("the named layer is in the frame")
}

#[cfg(debug_assertions)]
#[test]
fn stale_snapshot_in_a_root_body_names_its_read_site() {
    let label = Signal::labeled("window title", 1);
    let site = line!() + 1;
    let mut scene = scenario(move || text(label.get().to_string()).into_element());
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        scene.act("rename", || label.set(2));
    }))
    .expect_err("a later write must fault");
    let message = failure.downcast_ref::<String>().expect("diagnostic");
    for expected in ["stale snapshot", "app", "window title", &format!("{}:{site}:", file!())] {
        assert!(message.contains(expected), "{message}");
    }
    assert_eq!(label.get_untracked(), 1);
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_computed_in_a_body_rejects_a_source_change() {
    let count = Signal::labeled("count", 1_i32);
    let doubled = crate::Computed::new(move || count.get().saturating_mul(2));
    let site = line!() + 1;
    let _scene = scenario(move || text(doubled.get().to_string()).into_element());
    count.set(1);
    let failure = std::panic::catch_unwind(|| count.set(2)).expect_err("computed snapshot must fault");
    let message = failure.downcast_ref::<String>().expect("diagnostic");
    assert!(message.contains("invalidated by count"), "{message}");
    assert!(message.contains(&format!("{}:{site}:", file!())), "{message}");
    assert_eq!(count.get_untracked(), 1);
}

#[cfg(debug_assertions)]
fn snapshot_under_owner(read: fn(Signal<i32>) -> i32) {
    let label = Signal::new(1);
    let _scene = scenario(move || text(read(label).to_string()).into_element());
    assert!(
        std::panic::catch_unwind(|| label.set(2)).is_err(),
        "owner hid a body read"
    );
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_scope_run_in_a_body() {
    snapshot_under_owner(|s| crate::Scope::new().run(|| s.get()));
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_run_owned_in_a_body() {
    snapshot_under_owner(|s| crate::reactive::run_owned(crate::reactive::owner(), || s.get()));
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_detached_in_a_body() {
    snapshot_under_owner(|s| crate::detached(|| s.get()));
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_collection_read_names_the_label_and_site() {
    let rows = crate::Collection::new([1]);
    let site = line!() + 1;
    let _scene = scenario(move || text(rows.len().to_string()).into_element());
    let caught = std::panic::catch_unwind(|| rows.push(2)).expect_err("captured collection length");
    let message = caught.downcast_ref::<String>().expect("diagnostic");
    assert!(
        message.contains("collection") && message.contains(&format!("{}:{site}:", file!())),
        "{message}"
    );
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_free_trigger_rejects_all_notifications_atomically() {
    use std::{cell::Cell, rc::Rc};
    let value = Signal::labeled("notification", Rc::new(Cell::new(1)));
    let other = Signal::new(0);
    let runs = Rc::new(Cell::new(0_u32));
    let calls = Rc::clone(&runs);
    let _effect = crate::Effect::new(move || {
        other.get();
        calls.set(calls.get().saturating_add(1));
    });
    let _scene = scenario(move || text(value.with(|v| v.get()).to_string()).into_element());
    value.with_untracked(|v| v.set(2));
    let graph = crate::reactive::graph();
    let result = std::panic::catch_unwind(|| {
        crate::trigger(|| {
            other.get();
            value.with(|_| ());
        })
    });
    assert!(result.is_err(), "free trigger bypassed the captured signal");
    assert_eq!(crate::reactive::graph(), graph);
    assert_eq!(runs.get(), 1);
    crate::trigger(|| {
        other.get();
    });
    assert_eq!(runs.get(), 2);
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_in_a_layer_row_lives_until_the_control_removes_it() {
    let open = Signal::new(true);
    let title = Signal::labeled("row title", 1);
    let mut scene = scenario(move || {
        crate::component::show(
            move || open.get(),
            move || div().layer(Layer::new()).child(text(title.get().to_string())),
        )
        .into_element()
    });
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| title.set(2)));
    assert!(
        caught
            .expect_err("mounted row captured title")
            .downcast_ref::<String>()
            .is_some_and(|fault| fault.contains("row title") && fault.contains("stale snapshot"))
    );
    act(&mut scene, || open.set(false));
    act(&mut scene, || title.set(2));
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
    let (sleeper, pop) = (paint_position(&s, "sleeper"), paint_position(&s, "popover"));
    assert!(sleeper > pop, "woken last, it paints above: {sleeper} over {pop}");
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
            .walk()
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
