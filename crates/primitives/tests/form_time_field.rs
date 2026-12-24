//! Time-field behaviour and accessibility in a form.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use gui::events::{Modifiers, NamedKey};
use gui::prelude::*;
use gui::{Bind, Direction, Element, Scenario, Signal, div};
use primitives::Availability;
use primitives::date_field::{HourCycle, Precision, Segment};
use primitives::direction::ReadDirection;
use primitives::form::{Checks, FormField, OnChange, form_data, form_reset};
use primitives::time_field::{Time, TimeField, TimeFieldOptions};
use std::{cell::Cell, rc::Rc};

#[path = "support/blocks_a11y.rs"]
mod blocks_a11y;
use blocks_a11y::dump;

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 600, 1.0).expect("a scenario");
    s.settle().expect("settled");
    s
}

fn plain(s: &mut Scenario, k: NamedKey) {
    s.press(k, Modifiers::default());
    s.settle().expect("settled");
}

/// A time field to the second on 24 hours bound to `model`, its
/// availability and read-only state read from `usable`, in a form whose one
/// field is it.
fn time_form(
    model: Signal<Time>,
    usable: Signal<(Availability, bool)>,
) -> (Scenario, TimeField, FormField<Signal<Time>>) {
    let made = Rc::new(Cell::new(None::<(TimeField, FormField<Signal<Time>>)>));
    let probe = Rc::clone(&made);
    let s = scenario(move || {
        let probe = Rc::clone(&probe);
        gui::component::once::component(move || {
            let value = gui::component::once::use_model(Bind::default().with_model(model));
            let field = TimeField::new(
                value,
                move || {
                    let (availability, readonly) = usable.get();
                    TimeFieldOptions::default()
                        .availability(availability)
                        .readonly(readonly)
                        .hour_cycle(Some(HourCycle::H23))
                },
                ReadDirection::fixed(Direction::Ltr),
            );
            let checks = Checks::new(false, OnChange::Keep);
            // The form reads the control's own availability: the two agree.
            let form = FormField::new(model, checks, |_: &Time| Vec::new())
                .named("at")
                .availability(move || field.availability());
            probe.set(Some((field, form)));
            field.root(gui::row(|lay| {
                lay.each(
                    move || field.segments(),
                    |s| *s,
                    move |lay, row| {
                        let s = row.key();
                        lay.hug(
                            field.segment(
                                s,
                                div()
                                    .width(24.0)
                                    .height(20.0)
                                    .child(gui::text_bound(move || field.text(s))),
                            ),
                        );
                    },
                );
            }))
        })
        .into_element()
    });
    let (field, form) = made.get().expect("the field");
    (s, field, form)
}

#[test]
fn a_form_reset_empties_a_partly_typed_time_field() {
    let empty = Time::empty(Precision::Second);
    let model = Signal::new(empty);
    let (mut s, field, form) = time_form(model, Signal::new((Availability::Enabled, false)));
    s.act("focus the hour", || {
        field.focus_segment(Some(Segment::Hour));
    });
    s.settle().expect("settled");
    s.type_text("1");
    s.settle().expect("settled");
    let one = Time::parse("01:--:--");
    assert_eq!(field.value(), one, "1 waits in the hour");
    assert_eq!(model.get_untracked(), one, "the model holds what is shown");
    assert_eq!(
        model.get_untracked().value(),
        "",
        "the input's value is empty while partly typed"
    );
    assert_eq!(form_data(&[&form]), [("at".to_owned(), String::new())]);
    s.act("reset", || form_reset(&[&form]));
    s.settle().expect("settled");
    assert_eq!(field.value(), empty, "reset empties the typed hour, as Chrome's does");

    // A caller clearing the field clears it, whatever was typed.
    s.type_text("2");
    s.settle().expect("settled");
    assert_eq!(field.value().hour(), Some(2));
    s.act("clear", || model.set(empty));
    s.settle().expect("settled");
    assert_eq!(field.value(), empty);
    s.act("write", || model.set(Time::parse("10:30:00")));
    s.settle().expect("settled");
    assert_eq!(field.value().value(), "10:30:00");
}

/// A segment is typed into: a phone's keyboard comes up for it, and what an
/// input method commits runs through the segments as keys do.
#[test]
fn an_input_method_types_a_time() {
    let empty = Time::empty(Precision::Second);
    let usable = Signal::new((Availability::Enabled, false));
    let (mut s, field, _) = time_form(Signal::new(empty), usable);
    assert!(s.ime_target().is_none());
    s.act("focus the hour", || {
        field.focus_segment(Some(Segment::Hour));
    });
    s.settle().expect("settled");
    assert!(s.ime_target().is_some());
    s.compose("０９");
    s.settle().expect("settled");
    assert_eq!(field.value(), empty, "nothing before it commits");
    s.commit("０９３０");
    s.settle().expect("settled");
    assert_eq!(field.value().hour(), Some(9));
    assert_eq!(field.value(), Time::parse("09:30:--"));
    s.act("lock", || usable.set((Availability::Enabled, true)));
    s.commit("15");
    s.settle().expect("settled");
    assert_eq!(field.value(), Time::parse("09:30:--"), "read-only");
}

#[test]
fn time_segments_are_spin_buttons_stepped_by_assistive_technology() {
    let model = Signal::new(Time::parse("09:--:--"));
    let (mut s, field, _) = time_form(model, Signal::new((Availability::Enabled, false)));
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    insta::assert_snapshot!("time_a11y", dump(&tree));
    let hours = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == accesskit::Role::SpinButton && n.label() == Some("Hours"))
        .map(|(id, n)| {
            assert!(n.supports_action(accesskit::Action::Increment));
            *id
        })
        .expect("the hour segment");
    let out = s.send(gui::window::Input::Act(accesskit::ActionRequest {
        action: accesskit::Action::Increment,
        target_tree: accesskit::TreeId::ROOT,
        target_node: hours,
        data: None,
    }));
    s.settle().expect("settled");
    assert!(out.handled_by.is_some(), "Increment reaches the segment");
    assert_eq!(field.value().hour(), Some(10), "Increment steps as ArrowUp does");
    assert_eq!(model.get_untracked().hour(), Some(10));
}

#[test]
fn a_time_field_that_cannot_be_used_is_not_changed_and_its_form_agrees() {
    let model = Signal::new(Time::parse("09:--:--"));
    let usable = Signal::new((Availability::Disabled, false));
    let (mut s, field, form) = time_form(model, usable);
    s.settle().expect("settled");
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    insta::assert_snapshot!("time_disabled_a11y", dump(&tree));
    assert!(form_data(&[&form]).is_empty(), "a disabled field is not sent");
    plain(&mut s, NamedKey::Tab);
    assert!(!s.read(|| field.focused()), "a disabled segment takes no focus");

    s.act("unavailable", || usable.set((Availability::Unavailable, false)));
    s.act("focus the hour", || {
        field.focus_segment(Some(Segment::Hour));
    });
    s.settle().expect("settled");
    assert!(s.read(|| field.focused()), "an unavailable segment takes focus");
    plain(&mut s, NamedKey::ArrowUp);
    s.type_text("5");
    s.settle().expect("settled");
    assert_eq!(
        model.get_untracked(),
        Time::parse("09:--:--"),
        "nor arrows nor digits change it"
    );
    assert_eq!(form_data(&[&form]), [("at".to_owned(), String::new())], "it is sent");

    s.act("read-only", || usable.set((Availability::Enabled, true)));
    s.settle().expect("settled");
    plain(&mut s, NamedKey::ArrowDown);
    s.type_text("1");
    s.settle().expect("settled");
    assert_eq!(
        model.get_untracked(),
        Time::parse("09:--:--"),
        "read-only, it is not changed"
    );
    s.act("editable", || usable.set((Availability::Enabled, false)));
    s.settle().expect("settled");
    plain(&mut s, NamedKey::ArrowUp);
    assert_eq!(model.get_untracked().hour(), Some(10), "editable again, it steps");
}
