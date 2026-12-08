//! SLICE (M11, ADR-0026, ADR-0037): the run-once select. Its list is one
//! held layer that sleeps while closed, so opening and closing it mounts
//! nothing; its options' labels and availability are bindings. With the
//! failure-class tests the slice owes it: panic part-way (class 1),
//! re-entry (2), disposal mid-flight (3), nesting (7) and identity across
//! change (8). Every scenario runs with the cold check on.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a scenario that cannot run is a failed test; counters are small"
)]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::component::{once, show};
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::{Bind, Direction, Element, Positioning, Side, SideAlign, Signal, div, on_cleanup, text, text_bound};
use primitives::Availability;
use primitives::listbox::Bound;
use primitives::listbox::{Options, options_fn};
use primitives::select::Select;

const FRUITS: [(&str, &str); 4] = [
    ("apple", "Apple"),
    ("banana", "Banana"),
    ("cherry", "Cherry"),
    ("grape", "Grape"),
];

gui::engine_local! {
    [Fork] static SELECT: Cell<Option<Select<String, Option<String>>>> = Cell::new(None);
}

fn the_select() -> Select<String, Option<String>> {
    SELECT.get().expect("the select")
}

/// Mounts and cleanups of the options.
#[derive(Clone, Default)]
struct Probes {
    runs: Rc<Cell<u32>>,
    cleanups: Rc<Cell<u32>>,
}

impl Probes {
    fn counts(&self) -> (u32, u32) {
        (self.runs.get(), self.cleanups.get())
    }
}

/// A run-once select of the fruits: banana's label is `banana`'s.
fn fruit_select(value: Bind<Option<String>>, open: Bind<bool>, banana: Signal<String>, probes: &Probes) -> Element {
    let probes = probes.clone();
    once::component(move || {
        let select: Select<String, Option<String>> = Select::new(
            Bound::new(once::use_model(value.clone())),
            Bound::new(once::use_model(open.clone())),
            Direction::Ltr,
        );
        SELECT.set(Some(select));
        let state = ListState::new(30.0);
        state.fit_rows(Some(120.0));
        let source: Rc<dyn Options<String>> = Rc::new(options_fn(
            FRUITS.len(),
            |_| Availability::Enabled,
            move |i| {
                FRUITS.get(i).map_or("".into(), |&(v, label)| {
                    if v == "banana" {
                        banana.get().into()
                    } else {
                        label.into()
                    }
                })
            },
            |i| FRUITS.get(i).map(|&(v, _)| v.to_owned()),
        ));
        select.set_options(state, Rc::new(move || Rc::clone(&source)), false, 30.0);
        let p = probes.clone();
        let options = virtual_each_in(
            &state,
            select,
            |i| i,
            move |row| {
                let Ok(i) = usize::try_from(row.index_untracked()) else {
                    return div().into_element();
                };
                let Some(&(v, label)) = FRUITS.get(i) else {
                    return div().into_element();
                };
                let (runs, cleanups) = (Rc::clone(&p.runs), Rc::clone(&p.cleanups));
                once::component(move || {
                    runs.set(runs.get() + 1);
                    let cleanups = Rc::clone(&cleanups);
                    on_cleanup(move || cleanups.set(cleanups.get() + 1));
                    let option = div().named("option").height(30.0).width(200.0);
                    let option = if v == "banana" {
                        option.child(text_bound(move || banana.get()))
                    } else {
                        option.child(text(label))
                    };
                    select.option(option, row, v.to_owned()).aria_label(label)
                })
                .into_element()
            },
            move |d| select.viewport(d.named("viewport")),
        );
        let list = div()
            .named("list")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(200.0)
            .child(options);
        let below = Positioning::Anchored {
            side: Side::Bottom,
            align: SideAlign::Start,
            offset: 4.0,
            match_width: false,
            fit_height: false,
        };
        select.trigger_bound(
            div()
                .named("trigger")
                .aria_label("Fruit")
                .width(200.0)
                .height(30.0)
                .child(text_bound(move || {
                    select.shown().unwrap_or_else(|| "Pick a fruit".to_owned())
                }))
                .child(select.content_bound(list, move || below)),
        )
    })
    .into_element()
}

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 600, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    s
}

fn act(s: &mut Scenario, what: &str, f: impl FnOnce()) {
    s.act(what.to_owned(), f);
    s.settle().expect("settled");
}

/// Whether `label` is shown somewhere not invisible and not asleep.
fn shows(s: &Scenario, label: &str) -> bool {
    s.last().walk().any(|n| {
        !n.look.invisible && !n.look.dormant && gui::inspect::find_text(std::slice::from_ref(n), label).is_some()
    })
}

/// Whether the trigger shows `label`: a text inside its box.
fn trigger_shows(s: &Scenario, label: &str) -> bool {
    let nodes = &s.last().walk().cloned().collect::<Vec<_>>();
    let Some(t) = nodes.iter().find(|n| n.name == Some("trigger")) else {
        return false;
    };
    let t = t.bounds(gui::inspect::OUTSIDE);
    nodes.iter().any(|n| {
        let b = n.bounds(gui::inspect::OUTSIDE);
        !n.look.dormant
            && gui::inspect::find_text(std::slice::from_ref(n), label).is_some()
            && b.y >= t.y
            && b.y + b.height <= t.y + t.height
    })
}

/// Acceptance: opening and closing the list mounts no option and disposes
/// none; it is a layer only while open.
#[test]
fn opening_and_closing_the_list_mounts_no_option() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let banana = Signal::new("Banana".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || fruit_select(Bind::model(value), Bind::model(open), banana, &p));
    assert_eq!(probes.counts(), (4, 0), "the options are mounted once, closed");
    assert!(s.open_layers().is_empty(), "closed, the list is no layer");
    for round in 0..3 {
        act(&mut s, "open", || open.set(true));
        assert_eq!(s.open_layers().len(), 1, "open, round {round}");
        assert!(shows(&s, "Cherry"));
        act(&mut s, "close", || open.set(false));
        assert!(s.open_layers().is_empty(), "closed, round {round}");
        assert!(!shows(&s, "Cherry"), "asleep, not shown");
    }
    assert_eq!(
        probes.counts(),
        (4, 0),
        "nothing mounted or disposed by opening and closing"
    );
}

/// Picking an option chooses it, closes the list and shows it on the
/// trigger, with nothing built again.
#[test]
fn picking_an_option_shows_it_on_the_trigger() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let banana = Signal::new("Banana".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || fruit_select(Bind::model(value), Bind::model(open), banana, &p));
    assert!(trigger_shows(&s, "Pick a fruit"));
    act(&mut s, "open", || open.set(true));
    s.click_text("Cherry").expect("cherry on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("cherry"));
    assert!(!open.get_untracked(), "a single select closes as it picks");
    assert!(trigger_shows(&s, "Cherry"), "the trigger shows the pick");
    assert_eq!(probes.counts(), (4, 0));
}

/// Class 8 (identity across change): the chosen option's label changes
/// and the trigger follows it, nothing built again.
#[test]
fn a_label_edit_reaches_the_trigger_with_nothing_built_again() {
    let (value, open) = (Signal::new(Some("banana".to_owned())), Signal::new(false));
    let banana = Signal::new("Banana".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || fruit_select(Bind::model(value), Bind::model(open), banana, &p));
    assert!(trigger_shows(&s, "Banana"));
    act(&mut s, "rename", || banana.set("Plantain".to_owned()));
    assert!(trigger_shows(&s, "Plantain"), "the trigger follows the label");
    assert_eq!(probes.counts(), (4, 0));
    assert_eq!(the_select().options().map(|o| o.len()).unwrap_or(0), 4);
}

/// Class 1 (panic part-way): the caller's `on_change` panics on a pick;
/// the model was written, and the select goes on working.
#[test]
fn a_pick_whose_on_change_panics_leaves_the_select_consistent() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let banana = Signal::new("Banana".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let bind = Bind::model(value).on_change(|v: Option<String>| {
            assert!(v.as_deref() != Some("apple"), "the caller's callback fails on apple");
        });
        fruit_select(bind, Bind::model(open), banana, &p)
    });
    act(&mut s, "open", || open.set(true));
    let clicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.click_text("Apple")));
    assert!(clicked.is_err(), "the caller's callback panicked");
    s.settle().expect("settled after the panic");
    assert_eq!(
        value.get_untracked().as_deref(),
        Some("apple"),
        "written before the callback"
    );
    act(&mut s, "open again", || open.set(true));
    s.click_text("Grape").expect("grape on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("grape"));
    assert!(trigger_shows(&s, "Grape"));
    assert_eq!(probes.counts(), (4, 0));
}

/// Class 2 (re-entry): the value's `on_change` opens the list again in
/// the turn that closed it: one settled frame, one layer.
#[test]
fn an_on_change_that_reopens_the_list() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let banana = Signal::new("Banana".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let bind = Bind::model(value).on_change(move |_: Option<String>| {
            assert!(!open.get_untracked(), "the pick closes before calling the model");
            open.set(true);
        });
        fruit_select(bind, Bind::model(open), banana, &p)
    });
    act(&mut s, "open", || open.set(true));
    s.click_text("Cherry").expect("cherry on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("cherry"));
    assert!(open.get_untracked());
    assert_eq!(s.open_layers().len(), 1);
    assert_eq!(probes.counts(), (4, 0));
}

/// Class 3 (disposal mid-flight): the select is removed while its list is
/// open; its layer goes with it and every option is disposed once.
#[test]
fn a_select_removed_while_open() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let (alive, banana) = (Signal::new(true), Signal::new("Banana".to_owned()));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let p = p.clone();
        div()
            .child(show(
                move || alive.get(),
                move || fruit_select(Bind::model(value), Bind::model(open), banana, &p),
            ))
            .into_element()
    });
    act(&mut s, "open", || open.set(true));
    assert_eq!(s.open_layers().len(), 1);
    act(&mut s, "remove", || alive.set(false));
    assert!(s.open_layers().is_empty(), "its layer went with it");
    assert_eq!(probes.counts(), (4, 4), "each option disposed once");
    act(&mut s, "back", || alive.set(true));
    assert_eq!(s.open_layers().len(), 1, "back, open as its model says");
    assert_eq!(probes.counts(), (8, 4));
}

/// Class 7 (nesting): a select in a `show` in a panel that is kept hidden
/// (as a kept tab panel is): hidden and shown again, it opens, picks and
/// keeps its options.
#[test]
fn a_select_in_a_show_in_a_kept_panel() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let (hidden, inner, banana) = (Signal::new(false), Signal::new(true), Signal::new("Banana".to_owned()));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let p = p.clone();
        div()
            .child(
                div()
                    .invisible(move || hidden.get())
                    .inert(move || hidden.get())
                    .child(show(
                        move || inner.get(),
                        move || fruit_select(Bind::model(value), Bind::model(open), banana, &p),
                    )),
            )
            .into_element()
    });
    act(&mut s, "hide the panel", || hidden.set(true));
    act(&mut s, "show the panel", || hidden.set(false));
    act(&mut s, "open", || open.set(true));
    s.click_text("Banana").expect("banana on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("banana"));
    assert_eq!(probes.counts(), (4, 0), "hiding the panel mounts nothing");
    act(&mut s, "inner off and on", || inner.set(false));
    act(&mut s, "inner on", || inner.set(true));
    assert_eq!(probes.counts(), (8, 4));
    assert!(trigger_shows(&s, "Banana"));
    assert_eq!(
        the_select().options().map(|o| o.len()).unwrap_or(0),
        4,
        "the new select knows its options"
    );
}
