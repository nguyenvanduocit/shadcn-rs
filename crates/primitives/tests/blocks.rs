//! The building blocks in a window, by behaviour: a roving group's one Tab
//! stop and its keyboard table, typeahead's 1000 ms, the controlled and
//! uncontrolled value with one equality rule and its owner fixed at
//! creation, a form's reset of a text field, and what a screen reader is
//! told of a separator, a label, hidden text and a roving group (ADR-0025).

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a scenario that cannot run, or a node not found, is a failed test"
)]

use std::cell::Cell;
#[expect(clippy::disallowed_types, reason = "RefCell is used only for test-local state")]
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::events::{Modifiers, NamedKey};
use gui::prelude::*;
use gui::{Axis, Bind, Direction, Div, Element, FocusHandle, Model, Signal, TextField, div, text, text_input};
use primitives::form::{Checks, FormField, OnChange, form_data, form_reset};
use primitives::label::{Label, LabelFor};
use primitives::presence::{Presence, Present};
use primitives::roving::Nav;
use primitives::separator::Separator;
use primitives::typeahead::{RESET, Typeahead, next_match};
use primitives::visually_hidden::{Hidden, visually_hidden};
use primitives::{Availability, Item, Keymap, Roving};

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 600, 1.0).expect("a scenario");
    s.settle().expect("settled");
    s
}

/// Whether `h` holds focus in `s`'s window, read in a turn of it (outside
/// any turn, focus is the thread window's: ADR-0015).
fn focused(s: &mut Scenario, h: FocusHandle) -> bool {
    s.read(gui::focus::focused) == Some(h.id())
}

fn key(s: &mut Scenario, k: NamedKey, modifiers: Modifiers) {
    s.press(k, modifiers);
    s.settle().expect("settled");
}

fn plain(s: &mut Scenario, k: NamedKey) {
    key(s, k, Modifiers::default());
}

fn shift(s: &mut Scenario, k: NamedKey) {
    key(s, k, Modifiers::default().shift(true));
}

fn button(name: &'static str, focus: FocusHandle) -> Div {
    div().track_focus(focus).width(80.0).height(30.0).child(text(name))
}

/// Four radios, A to D, C disabled, B checked; a button on each side.
struct Radios {
    before: FocusHandle,
    after: FocusHandle,
    items: [FocusHandle; 4],
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    moved: Rc<RefCell<Vec<&'static str>>>,
}

fn radios(keymap: Keymap, direction: Direction) -> (Scenario, Radios) {
    let r = Radios {
        before: FocusHandle::new(),
        after: FocusHandle::new(),
        items: [
            FocusHandle::new(),
            FocusHandle::new(),
            FocusHandle::new(),
            FocusHandle::new(),
        ],
        moved: Rc::default(),
    };
    let (before, after, items, moved) = (r.before, r.after, r.items, Rc::clone(&r.moved));
    let s = scenario(move || {
        let moved = Rc::clone(&moved);
        div()
            .child(button("before", before))
            .child(gui::component::once::component(move || {
                let group = Roving::<&'static str>::new(keymap, direction);
                let moved = Rc::clone(&moved);

                let mut row = div().role(gui::Role::RadioGroup).display(Display::Flex);
                for (i, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
                    let item = Item::new(name, items[i])
                        .label(name)
                        .active(name == "B")
                        .availability(Availability::from_disabled(name == "C"));
                    let moved = Rc::clone(&moved);
                    let focus = item.focus;
                    let d = div()
                        .role(gui::Role::RadioButton)
                        .width(40.0)
                        .height(30.0)
                        .child(text(name));
                    // The item's own keys first, the rest to the group.
                    row = row.child(group.item(d, item).on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) {
                            moved.borrow_mut().push("enter");
                            return true;
                        }
                        group.key(focus, ev).consumed()
                    }));
                }
                row.into_element()
            }))
            .child(button("after", after))
            .into_element()
    });
    (s, r)
}

#[test]
fn a_roving_group_is_one_tab_stop_entered_at_its_active_item() {
    let (mut s, r) = radios(Keymap::RADIO_GROUP, Direction::Ltr);
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.before));
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.items[1]), "Tab enters at the checked radio, B");
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.after), "one press leaves the group");
    shift(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.items[1]), "Shift+Tab enters at the same item");
    plain(&mut s, NamedKey::ArrowRight);
    assert!(focused(&mut s, r.items[3]), "the disabled C is passed");
    shift(&mut s, NamedKey::Tab);
    assert!(
        focused(&mut s, r.before),
        "Shift+Tab leaves in one press, from any item"
    );
    plain(&mut s, NamedKey::Tab);
    assert!(
        focused(&mut s, r.items[1]),
        "the active item wins over the last focused"
    );
}

#[test]
fn moving_the_tab_stop_renders_none_of_the_groups_items() {
    let (mut s, r) = radios(Keymap::RADIO_GROUP, Direction::Ltr);
    let at_start = gui::component::stats().setups;
    plain(&mut s, NamedKey::Tab);
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.items[1]));
    plain(&mut s, NamedKey::ArrowRight);
    plain(&mut s, NamedKey::ArrowRight);
    assert!(focused(&mut s, r.items[0]), "D, then around to A");
    plain(&mut s, NamedKey::Tab);
    assert!(
        focused(&mut s, r.after),
        "the bound stop still lets Tab leave in one press"
    );
    shift(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, r.items[1]), "and enters at the active item again");
    assert_eq!(
        gui::component::stats().setups,
        at_start,
        "the stop is bound to the node: no item rendered again"
    );
}

#[test]
fn the_keyboard_table_wraps_as_the_keymap_says_and_turns_right_to_left() {
    let (mut s, r) = radios(Keymap::RADIO_GROUP, Direction::Ltr);
    s.act("focus B", || r.items[1].focus());
    s.settle().expect("settled");
    // (key, where focus is after it)
    let table = [
        (NamedKey::ArrowRight, 3),
        (NamedKey::ArrowRight, 0),
        (NamedKey::ArrowLeft, 3),
        (NamedKey::ArrowDown, 0),
        (NamedKey::ArrowUp, 3),
        (NamedKey::Home, 0),
        (NamedKey::End, 3),
        (NamedKey::PageUp, 0),
        (NamedKey::PageDown, 3),
    ];
    for (k, at) in table {
        plain(&mut s, k);
        assert!(focused(&mut s, r.items[at]), "{k:?} reaches item {at}");
    }
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default().control(true));
    assert!(focused(&mut s, r.items[3]), "Control with an arrow does not move");
    plain(&mut s, NamedKey::Enter);
    assert_eq!(*r.moved.borrow(), ["enter"], "the item's own handler takes its keys");

    let (mut s, r) = radios(Keymap::ROVING, Direction::Rtl);
    s.act("focus A", || r.items[0].focus());
    s.settle().expect("settled");
    plain(&mut s, NamedKey::ArrowLeft);
    assert!(focused(&mut s, r.items[1]), "right to left, ArrowLeft goes forward");
    plain(&mut s, NamedKey::ArrowRight);
    plain(&mut s, NamedKey::ArrowRight);
    assert!(focused(&mut s, r.items[0]), "without wrap, the first item stays");
}

#[test]
fn an_item_focused_from_code_as_it_mounts_is_the_groups_last() {
    let (before, after) = (FocusHandle::new(), FocusHandle::new());
    let items = [FocusHandle::new(), FocusHandle::new(), FocusHandle::new()];
    let more = Signal::new(false);
    let mut s = scenario(move || {
        div()
            .child(button("before", before))
            .child(gui::component::once::component(move || {
                let group = Roving::<usize>::new(Keymap::ROVING, Direction::Ltr);

                gui::row(|row| {
                    let item =
                        move |index: usize| group.item(div().width(40.0).height(30.0), Item::new(index, items[index]));
                    row.hug(item(0));
                    row.hug(item(1));
                    row.show(
                        move || more.get(),
                        move |r| {
                            r.hug(item(2));
                        },
                    );
                })
                .into_element()
            }))
            .child(button("after", after))
            .into_element()
    });
    // The third item mounts and takes focus in one tick, before layout.
    s.act("mount and focus C", || {
        more.set(true);
        items[2].focus();
    });
    s.settle().expect("settled");
    assert!(focused(&mut s, items[2]));
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, after));
    shift(&mut s, NamedKey::Tab);
    assert!(
        focused(&mut s, items[2]),
        "Shift+Tab enters at the item that held focus last"
    );
}

#[test]
fn a_key_from_a_descendant_is_not_the_groups() {
    let group_items = Rc::new(Cell::new(None::<Roving<u8>>));
    let probe = Rc::clone(&group_items);
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let mut s = scenario(move || {
        let probe = Rc::clone(&probe);
        gui::component::once::component(move || {
            let group = Roving::<u8>::new(Keymap::ROVING, Direction::Ltr);
            probe.set(Some(group));

            div()
                .child(group.item(div().width(40.0).height(30.0), Item::new(0, a)))
                .child(group.item(div().width(40.0).height(30.0), Item::new(1, b)))
                .into_element()
        })
        .into_element()
    });
    let group = group_items.get().expect("the group");
    let down = gui::KeyEvent::for_test(gui::Key::Named(NamedKey::ArrowDown), None, Modifiers::default());
    assert_eq!(
        s.read(|| group.key(a, &down)),
        Nav::Ignored,
        "item A does not hold focus"
    );
    s.act("focus A", || a.focus());
    s.settle().expect("settled");
    // The key is the window's: handled in a turn of it (ADR-0015).
    assert_eq!(s.read(|| group.key(a, &down)), Nav::Moved(1));
    s.settle().expect("settled");
    assert_eq!(
        s.read(|| group.key(b, &down)),
        Nav::Stayed,
        "past the end without wrap: consumed, stays"
    );
}

#[test]
fn typeahead_forgets_its_search_1000_ms_after_the_last_key() {
    const WORDS: [&str; 4] = ["Apple", "Banana", "Blueberry", "Cherry"];
    let handles = [
        FocusHandle::new(),
        FocusHandle::new(),
        FocusHandle::new(),
        FocusHandle::new(),
    ];
    let search = Rc::new(Cell::new(None::<Typeahead>));
    let probe = Rc::clone(&search);
    let mut s = scenario(move || {
        let probe = Rc::clone(&probe);
        gui::component::once::component(move || {
            let t = Typeahead::new();
            probe.set(Some(t));

            let mut list = div().on_key_down(move |ev| {
                let Some(c) = t.typed(ev) else { return false };
                let current = handles.iter().position(|h| h.is_focused());
                let items = primitives::collection::from_fn(
                    WORDS.len(),
                    |_| Availability::Enabled,
                    |i| std::borrow::Cow::Borrowed(WORDS[i]),
                );
                if let Some(i) = t.find(c, &items, current) {
                    handles[i].focus();
                }
                true
            });
            for (w, h) in WORDS.into_iter().zip(handles) {
                list = list.child(div().track_focus(h).height(20.0).child(text(w)));
            }
            list.into_element()
        })
        .into_element()
    });
    let t = search.get().expect("the typeahead");
    s.act("focus Apple", || handles[0].focus());
    s.settle().expect("settled");
    s.type_text("b");
    s.settle().expect("settled");
    assert!(s.read(|| handles[1].is_focused()), "b reaches Banana");
    s.wait(Duration::from_millis(500));
    s.type_text("l");
    s.settle().expect("settled");
    assert!(
        s.read(|| handles[2].is_focused()),
        "bl, typed within the second, reaches Blueberry"
    );
    assert_eq!(t.search(), "bl");
    s.wait(RESET - Duration::from_millis(10));
    s.settle().expect("settled");
    assert_eq!(t.search(), "bl", "still there just before 1000 ms");
    s.wait(Duration::from_millis(20));
    s.settle().expect("settled");
    assert_eq!(t.search(), "", "gone 1000 ms after the last key");
    s.type_text("b");
    s.settle().expect("settled");
    assert!(
        s.read(|| handles[1].is_focused()),
        "a new search: b from Blueberry wraps to Banana"
    );
    // The rule itself, on the whole list.
    let items = primitives::collection::from_fn(
        WORDS.len(),
        |_| Availability::Enabled,
        |i| std::borrow::Cow::Borrowed(WORDS[i]),
    );
    assert_eq!(next_match(&items, "bbb", Some(1)), Some(2), "a repeated letter cycles");
}

fn probe(bind: Bind<String>) -> (Scenario, gui::component::once::UseModel<String>) {
    let writer = Rc::new(Cell::new(None));
    let keep = Rc::clone(&writer);
    let scenario = scenario(move || {
        let keep = Rc::clone(&keep);
        let bind = bind.clone();
        gui::component::once::component(move || {
            let value = gui::component::once::use_model(bind);
            keep.set(Some(value));
            gui::text_bound(move || value.get().unwrap_or_default())
        })
        .into_element()
    });
    (scenario, writer.get().expect("the mounted model"))
}

#[test]
fn controlled_and_uncontrolled_with_one_equality_rule_and_a_fixed_owner() {
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let hear = || {
        let heard = Rc::clone(&heard);
        move |v: String| heard.borrow_mut().push(v)
    };
    let (mut s, value) = probe(Bind::default_value("a".to_owned()).on_change(hear()));
    assert!(!value.is_controlled());
    s.act("write", || {
        value.set("b".into());
        value.set("b".into());
    });
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("b"));
    assert_eq!(*heard.borrow(), ["b"]);
    drop(s);
    value.set("late".into());
    assert_eq!(value.get_untracked(), None);
    assert_eq!(*heard.borrow(), ["b"]);

    heard.borrow_mut().clear();
    let (mut s, value) = probe(Bind::value("x".to_owned()).on_change(hear()));
    assert!(value.is_controlled());
    s.act("request y", || value.set("y".into()));
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("x"));
    assert_eq!(*heard.borrow(), ["y"]);
    drop(s);

    heard.borrow_mut().clear();
    let shared = Model::local("m".to_owned());
    let (mut s, value) = probe(Bind::model(shared.clone()).on_change(hear()));
    s.act("caller writes", || shared.set("pushed".into()));
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("pushed"));
    assert!(heard.borrow().is_empty());
    s.act("write n", || {
        value.set("n".into());
        value.set("n".into());
    });
    s.settle().expect("settled");
    assert_eq!(shared.get_untracked(), "n");
    assert_eq!(*heard.borrow(), ["n"]);
}

#[test]
fn a_form_reset_puts_a_typed_field_back() {
    let field = TextField::new("start");
    let form = Rc::new(Cell::new(None::<FormField<TextField>>));
    let probe = Rc::clone(&form);
    let mut s = scenario(move || {
        let probe = Rc::clone(&probe);
        gui::component::once::component(move || {
            let checks = Checks::new(false, OnChange::Keep);
            let title = FormField::new(field, checks, |v: &String| {
                if v.is_empty() {
                    vec!["Required".to_owned()]
                } else {
                    Vec::new()
                }
            })
            .named("title");
            probe.set(Some(title));
            div().child(text_input(&field).width(200.0).height(30.0)).into_element()
        })
        .into_element()
    });
    let title = form.get().expect("the field");
    s.act("focus", || field.focus.focus());
    s.settle().expect("settled");
    s.type_text("ed");
    s.settle().expect("settled");
    assert_eq!(field.edit.with_untracked(|e| e.text().to_owned()), "started");
    assert_eq!(form_data(&[&title]), [("title".to_owned(), "started".to_owned())]);
    s.act("reset", || form_reset(&[&title]));
    s.settle().expect("settled");
    assert_eq!(
        field.edit.with_untracked(|e| e.text().to_owned()),
        "start",
        "the field shows its first value again"
    );
}

#[test]
fn presence_tells_its_four_stages_as_the_engine_reaches_them() {
    use gui::{Animation, Stage};
    let open = Signal::new(true);
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    let seen = Rc::new(RefCell::new(Vec::<Stage>::new()));
    let log = Rc::clone(&seen);
    let mut s = scenario(move || {
        let log = Rc::clone(&log);
        gui::component::once::component(move || {
            let log = Rc::clone(&log);
            let present = Present::new(
                move || Presence::of(open.get(), false),
                move |st| log.borrow_mut().push(st),
            );
            div()
                .child(present.view({
                    div()
                        .width(50.0)
                        .height(50.0)
                        .animation(Some(Animation::enter().fade(0.0)))
                        .exit_animation(Some(Animation::exit().fade(0.0)))
                }))
                .into_element()
        })
        .into_element()
    });
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    let take = |seen: &Rc<RefCell<Vec<Stage>>>| std::mem::take(&mut *seen.borrow_mut());
    assert_eq!(
        take(&seen),
        [Stage::Entering, Stage::Entered],
        "a still frame ends the entry as it starts"
    );
    s.play_motion();
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [Stage::Exiting], "the exit starts");
    s.wait(Duration::from_millis(100));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [], "the 150 ms exit is still playing");
    s.wait(Duration::from_millis(60));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [Stage::Exited], "and has ended");

    s.act("open", || open.set(true));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [Stage::Entering]);
    s.wait(Duration::from_millis(160));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [Stage::Entered], "the entry ends on the engine's clock");

    // Shown again before its exit ends: no end of exit, a new entry.
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    s.wait(Duration::from_millis(50));
    s.settle().expect("settled");
    s.act("open again", || open.set(true));
    s.settle().expect("settled");
    s.wait(Duration::from_millis(200));
    s.settle().expect("settled");
    assert_eq!(take(&seen), [Stage::Exiting, Stage::Entering, Stage::Entered]);
}

#[test]
fn a_kept_part_tells_its_stages_itself() {
    use gui::Stage;
    let open = Signal::new(true);
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    let seen = Rc::new(RefCell::new(Vec::<Stage>::new()));
    let log = Rc::clone(&seen);
    let mut s = scenario(move || {
        let log = Rc::clone(&log);
        gui::component::once::component(move || {
            let log = Rc::clone(&log);
            let present = Present::new(
                move || Presence::of(open.get(), true),
                move |st| log.borrow_mut().push(st),
            );
            div().child(present.view(div().width(50.0).height(50.0))).into_element()
        })
        .into_element()
    });
    assert_eq!(*seen.borrow(), [Stage::Entering, Stage::Entered]);
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    s.act("open", || open.set(true));
    s.settle().expect("settled");
    assert_eq!(
        *seen.borrow(),
        [
            Stage::Entering,
            Stage::Entered,
            Stage::Exiting,
            Stage::Exited,
            Stage::Entering,
            Stage::Entered
        ]
    );
}

#[path = "support/blocks_a11y.rs"]
mod blocks_a11y;
use blocks_a11y::dump;

#[test]
fn what_a_screen_reader_is_told() {
    let (a, b, check) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let toggled = Rc::new(Cell::new(0));
    let toggles = Rc::clone(&toggled);
    let usable = Signal::new(Availability::Enabled);
    let mut s = scenario(move || {
        let toggles = Rc::clone(&toggles);
        gui::component::once::component(move || {
            let label = Label::new();
            let group = Roving::<u8>::new(Keymap::TOGGLE_GROUP, Direction::Ltr);
            let toggles = Rc::clone(&toggles);
            let act = gui::Callback::new(move |()| toggles.set(toggles.get() + 1));
            div()
                .child(label.label(
                    div().width(80.0).height(20.0).child(text("Accept")),
                    LabelFor::Activate(check, act),
                    move || usable.get(),
                ))
                .child(
                    label.control(
                        div()
                            .role(gui::Role::CheckBox)
                            .track_focus(check)
                            .width(16.0)
                            .height(16.0),
                    ),
                )
                .child(Separator::DEFAULT.apply(div().height(1.0)))
                .child(Separator::new(Axis::Vertical, false).apply(div().width(1.0).height(20.0)))
                .child(
                    div()
                        .role(gui::Role::Button)
                        .focusable()
                        .child(visually_hidden(div().child(text("Close")), Hidden::Visually)),
                )
                .child(visually_hidden(div().child(text("Gone")), Hidden::Fully))
                .child(
                    div()
                        .role(gui::Role::Toolbar)
                        .child(group.item(div().role(gui::Role::Button).child(text("Bold")), Item::new(0, a)))
                        .child(group.item(
                            div().role(gui::Role::Button).child(text("Italic")),
                            Item::new(1, b).availability(Availability::Disabled),
                        )),
                )
                .into_element()
        })
        .into_element()
    });
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    let dumped = dump(&tree);
    assert!(!dumped.contains("Gone"), "fully hidden text is not read:\n{dumped}");
    insta::assert_snapshot!("blocks_a11y", dumped);
    s.click_text("Accept").expect("the label takes clicks");
    s.settle().expect("settled");
    assert_eq!(toggled.get(), 1, "a click on the label acts on its control");
    assert!(focused(&mut s, check), "and focuses it");

    // As `<label>` for a disabled `<input>`: nothing happens.
    check.blur();
    usable.set(Availability::Disabled);
    s.settle().expect("settled");
    s.click_text("Accept").expect("the label takes clicks");
    s.settle().expect("settled");
    assert_eq!(toggled.get(), 1, "a disabled control is not acted on");
    assert!(!focused(&mut s, check), "nor focused");

    // An unavailable control is focused (it stays in the tab order) but
    // not acted on.
    usable.set(Availability::Unavailable);
    s.settle().expect("settled");
    s.click_text("Accept").expect("the label takes clicks");
    s.settle().expect("settled");
    assert_eq!(toggled.get(), 1, "an unavailable control is not acted on");
    assert!(focused(&mut s, check), "but is focused");
}

#[test]
fn a_highlight_moves_by_data_index_to_rows_never_built() {
    use std::borrow::Cow;

    use gui::list::{ListState, virtual_each};
    use primitives::collection::{from_fn, step_in_list};

    const ROWS: usize = 1_000_000;
    let list = ListState::new(30.0);
    let active = Signal::new(Some(0_usize));
    let root = FocusHandle::new();
    let st = list;
    let mut s = scenario(move || {
        // The last row is disabled: End lands on the one before it.
        let data = |i: usize| Availability::from_disabled(i == ROWS - 1);
        div()
            .width(300.0)
            .track_focus(root)
            .on_key_down({
                move |ev| {
                    let items = from_fn(ROWS, data, |i| Cow::Owned(format!("row {i}")));
                    let from = active.get_untracked();
                    let to = step_in_list(&st, Keymap::LIST, Direction::Ltr, ev, &items, from, |i| {
                        u64::try_from(i).ok()
                    });
                    if let Nav::Moved(i) = to {
                        active.set(Some(i));
                    }
                    to.consumed()
                }
            })
            .child({
                gui::Effect::new(move || st.set_active(active.get().and_then(|i| u64::try_from(i).ok())));
                virtual_each(
                    &st,
                    || u64::try_from(ROWS).unwrap_or(u64::MAX),
                    |i| i,
                    |row| text(format!("row {}", row.key())).into_element(),
                )
                .height(300.0)
            })
            .into_element()
    });
    s.act("focus", || root.focus());
    s.settle().expect("settled");
    assert!(s.locate("row 999998").is_err(), "far rows are not built");
    plain(&mut s, NamedKey::End);
    assert_eq!(
        active.get_untracked(),
        Some(ROWS - 2),
        "End skips the disabled last row, by data"
    );
    assert!(s.locate("row 999998").is_ok(), "and the row reached is built and shown");
    plain(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        active.get_untracked(),
        Some(ROWS - 2),
        "the list's keymap stops at the end"
    );
    plain(&mut s, NamedKey::Home);
    assert_eq!(active.get_untracked(), Some(0));
    assert!(s.locate("row 0").is_ok());
    assert!(list.window().start < 10, "scrolled back to the top");
}

/// Three toolbar buttons, Y unavailable: each click pushes its name.
#[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
fn toolbar() -> (Scenario, [FocusHandle; 3], Rc<RefCell<Vec<&'static str>>>) {
    let items = [FocusHandle::new(), FocusHandle::new(), FocusHandle::new()];
    #[expect(clippy::disallowed_types, reason = "test-local state read back by the fixture")]
    let clicked: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let log = Rc::clone(&clicked);
    let s = scenario(move || {
        let log = Rc::clone(&log);
        gui::component::once::component(move || {
            let group = Roving::<&'static str>::new(Keymap::TOOLBAR, Direction::Ltr);
            let log = Rc::clone(&log);

            let mut row = div().role(gui::Role::Toolbar).display(Display::Flex);
            for (i, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                let availability = if name == "Y" {
                    Availability::Unavailable
                } else {
                    Availability::Enabled
                };
                let log = Rc::clone(&log);
                let d = div()
                    .role(gui::Role::Button)
                    .aria_label(name)
                    .width(40.0)
                    .height(30.0)
                    .child(text(name));
                row = row.child(
                    group
                        .item(d, Item::new(name, items[i]).label(name).availability(availability))
                        .on_click(move |_| log.borrow_mut().push(name)),
                );
            }
            row.into_element()
        })
        .into_element()
    });
    (s, items, clicked)
}

#[test]
fn an_unavailable_item_takes_focus_and_is_read_as_disabled_but_is_not_acted_on() {
    let (mut s, items, clicked) = toolbar();
    plain(&mut s, NamedKey::Tab);
    assert!(focused(&mut s, items[0]));
    plain(&mut s, NamedKey::ArrowRight);
    assert!(focused(&mut s, items[1]), "navigation stops on the unavailable Y");
    plain(&mut s, NamedKey::Enter);
    plain(&mut s, NamedKey::Space);
    assert!(clicked.borrow().is_empty(), "Enter and Space do not press it");
    assert!(s.click_text("Y").is_err(), "the pointer's click reaches no handler");
    s.settle().expect("settled");
    s.click_text("X").expect("X takes its click");
    s.settle().expect("settled");
    assert_eq!(*clicked.borrow(), ["X"]);

    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    insta::assert_snapshot!("unavailable_a11y", dump(&tree));
    let node = |label: &str| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Button && n.label() == Some(label))
            .map(|(id, n)| (*id, n.clone()))
            .expect("the button")
    };
    let (y, yn) = node("Y");
    assert!(yn.is_disabled(), "Y is read as disabled (aria-disabled)");
    assert!(yn.supports_action(accesskit::Action::Focus), "and still takes focus");
    assert!(!yn.supports_action(accesskit::Action::Click), "but offers no Click");
    let (_, xn) = node("X");
    assert!(!xn.is_disabled() && xn.supports_action(accesskit::Action::Click));
    s.send(gui::window::Input::Act(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: y,
        data: None,
    }));
    s.settle().expect("settled");
    assert_eq!(*clicked.borrow(), ["X"], "a screen reader's Click does not act on it");
}

#[test]
fn a_changed_member_builds_one_item_for_all_three_bindings() {
    #[derive(Clone)]
    struct Value;
    let count = Rc::new(Cell::new(0usize));
    let calls = Rc::clone(&count);
    let available = Signal::new(Availability::Enabled);
    let mut s = scenario(move || {
        let calls = Rc::clone(&calls);
        gui::component::once::component(move || {
            let members = primitives::collection::Collection::new();
            let focus = FocusHandle::new();
            members.item_bound(div(), focus, move || {
                if !gui::engine::forking() {
                    calls.set(calls.get() + 1);
                }
                Item::new(Value, focus).availability(available.get())
            })
        })
        .into_element()
    });
    let before = count.get();
    s.act("disable member", || available.set(Availability::Disabled));
    s.settle().expect("disabled");
    assert_eq!(count.get(), before + 1);
}

#[test]
fn an_open_popper_follows_its_alignment_handle() {
    let first = gui::NodeRef::new();
    let second = gui::NodeRef::new();
    let part = gui::NodeRef::new();
    let target = Signal::new(first);
    let mut s = scenario(move || {
        gui::component::once::component(move || {
            let anchor = div()
                .width(180.0)
                .child(
                    div()
                        .padding_left(12.0)
                        .child(div().named("first").node_ref(first).size(8.0)),
                )
                .child(
                    div()
                        .padding_left(36.0)
                        .child(div().named("second").node_ref(second).size(8.0)),
                )
                .child(gui::deferred_at(
                    move || primitives::popper::over(part, target.get(), Direction::Ltr, 0.0),
                    div().named("popup").node_ref(part).size(40.0),
                ));
            div().padding_left(40.0).child(anchor)
        })
        .into_element()
    });
    let geometry = |s: &Scenario, name| {
        let node = s.last().walk().find(|n| n.name == Some(name)).expect("mounted");
        (node.id, node.bounds(gui::inspect::OUTSIDE).x)
    };
    let (id, x) = geometry(&s, "popup");
    let (_, first_x) = geometry(&s, "first");
    let (_, second_x) = geometry(&s, "second");
    assert!(second_x > first_x);
    assert!((x - first_x).abs() < f32::EPSILON, "popup {x}, first target {first_x}");
    s.act("align with second", || target.set(second));
    s.settle().expect("popup moved");
    let (after, x) = geometry(&s, "popup");
    assert_eq!(id, after);
    assert!(
        (x - second_x).abs() < f32::EPSILON,
        "popup {x}, second target {second_x}"
    );
}

#[test]
fn a_kept_content_is_named_only_while_open() {
    use primitives::relation::{Linked, Points};
    for points in [Points::Controls, Points::DescribedBy] {
        let open = Signal::new(false);
        let mut s = scenario(move || {
            gui::component::once::component(move || {
                let pair = Linked::new(points);
                div()
                    .child(pair.trigger(div().role(gui::Role::Button).aria_label("Show"), open))
                    .child(pair.content(div().role(gui::Role::Group).aria_label("Details"), false))
            })
            .into_element()
        });
        let mut ts = gui::text::TextSystem::new();
        for expanded in [false, true, false] {
            s.act("toggle", || open.set(expanded));
            s.settle().expect("settled");
            let tree = gui::access::tree(s.last(), None, 1.0, "w", &mut ts);
            let node = |name| {
                tree.nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(name))
                    .expect("mounted")
            };
            let targets = match points {
                Points::Controls => node("Show").1.controls(),
                Points::DescribedBy => node("Show").1.described_by(),
            };
            let content = node("Details").0;
            assert_eq!(targets, if expanded { std::slice::from_ref(&content) } else { &[] });
        }
    }
}
