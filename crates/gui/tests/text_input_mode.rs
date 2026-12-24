//! Live input settings preserve the focused editor.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "missing scenario output fails the test"
)]
use gui::prelude::*;
use gui::{InputType, Scenario, Signal, TextField, div, text_input};

fn scene(state: Signal<u8>, field: TextField, siblings: usize) -> Scenario {
    let observed = Signal::new(false);
    Scenario::measuring(
        move || {
            let mut root = div().child(
                text_input(&field)
                    .named("field")
                    .aria_readonly(true)
                    .read_only(move || {
                        let value = state.get();
                        assert_ne!(value, 2, "mode panic");
                        if observed.get_untracked() != (value == 1) {
                            observed.set(value == 1);
                        }
                        value == 1
                    }),
            );
            for _ in 0..siblings {
                root = root.child(div().size(1.0));
            }
            root.into_element()
        },
        320,
        100,
        1.0,
    )
    .expect("scenario")
}

fn node(s: &Scenario) -> &gui::layout::FrameNode {
    s.last().walk().find(|n| n.name == Some("field")).expect("field")
}

fn readonly(s: &Scenario) -> bool {
    matches!(&node(s).content, gui::layout::Content::Input { mode, .. } if mode.read_only)
}

#[test]
fn classes_2_6_8_11_13_toggle_at_the_next_event() {
    for siblings in [0, 1000] {
        let field = TextField::new("");
        let state = Signal::new(0);
        let mut s = scene(state, field, siblings);
        s.settle().expect("mount");
        s.act("focus", || field.focus.focus());
        s.type_text("a");
        s.settle().expect("typed");
        assert_eq!(field.text(), "a");
        let id = node(&s).id;
        let before = gui::component::stats();
        s.act("lock", || state.set(1));
        s.type_text("b");
        assert_eq!(field.text(), "a");
        let costs = s.frame("locked").expect("frame").bindings;
        assert!(readonly(&s));
        assert_eq!(node(&s).id, id);
        assert!(s.read(|| field.focus.is_focused()));
        let after = gui::component::stats();
        let setups = after.setups - before.setups;
        let unmounts = after.unmounts - before.unmounts;
        assert_eq!((setups, unmounts, costs), (0, 0, 1));
        println!("TEXT_INPUT_MODE-MEASURE lock-{siblings}: setups {setups} unmounts {unmounts} bindings {costs}");
        let tree = gui::access::tree(s.last(), None, 1.0, "field", &mut gui::text::TextSystem::new());
        let (target, input) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == gui::Role::TextInput)
            .expect("accessible field");
        assert!(input.is_read_only());
        assert!(!input.supports_action(accesskit::Action::SetValue));
        s.send(gui::window::Input::Act(accesskit::ActionRequest {
            action: accesskit::Action::SetValue,
            target_tree: accesskit::TreeId::ROOT,
            target_node: *target,
            data: Some(accesskit::ActionData::Value("late".into())),
        }));
        assert_eq!(field.text(), "a");
        s.act("unlock", || state.set(0));
        s.type_text("b");
        assert_eq!(field.text(), "ab");
        s.settle().expect("edited");
        s.act("lock again", || state.set(1));
        let report = s.frame("mode only").expect("frame");
        assert_eq!(report.visits.resolved, 1, "siblings {siblings}");
        assert_eq!(report.visits.rebuilt, 0);
    }
}

#[test]
fn class_1_mode_holds_after_panic() {
    let field = TextField::new("");
    let state = Signal::new(1);
    let mut s = scene(state, field, 0);
    s.settle().expect("mount");
    s.act("fail", || state.set(2));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
    s.settle().expect("held");
    assert!(readonly(&s));
    s.act("recover", || state.set(0));
    s.settle().expect("recovered");
    assert!(!readonly(&s));
}

#[test]
fn class_10_switch_ends_composition_with_original_selection() {
    for password in [false, true] {
        let field = TextField::new("cat");
        let changed = Signal::new(false);
        let mut s = Scenario::measuring(
            move || {
                text_input(&field)
                    .named("field")
                    .aria_readonly(move || !password && changed.get())
                    .input_type(move || {
                        if password && changed.get() {
                            InputType::Password
                        } else {
                            InputType::Text
                        }
                    })
                    .into_element()
            },
            300,
            100,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mount");
        s.act("select", || {
            field.focus.focus();
            field.edit.update(|e| e.select_all());
        });
        s.compose("dog");
        assert!(field.edit.with_untracked(|e| e.preedit().is_some()));
        s.act("switch", || changed.set(true));
        s.settle().expect("switch");
        assert!(field.edit.with_untracked(|e| e.preedit().is_none()));
        assert_eq!(field.text(), "cat");
        assert_eq!(field.edit.with_untracked(|e| e.selection()), (0, 3));
        let gui::layout::Content::Input { edit, .. } = &node(&s).content else {
            panic!("missing input")
        };
        assert_eq!(edit.text.as_ref(), if password { "•••" } else { "cat" });
        s.act("restore", || changed.set(false));
        s.type_text("a");
        assert_eq!(field.text(), "a");
    }
}

/// Typing Vietnamese composes nearly always: whatever the user does next,
/// what is composed is typed where it stands, once.
#[test]
fn what_is_composed_is_typed_where_it_stands_by_a_press_or_a_move_of_focus() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        ClickBefore,
        ClickOther,
        ClickButton,
        Tab,
        TapBefore,
    }
    use Then::{ClickBefore, ClickButton, ClickOther, Tab, TapBefore};
    for then in [ClickBefore, ClickOther, ClickButton, Tab, TapBefore] {
        // Something selected takes the composition's place.
        for (from, before) in [(7, "toi la "), (4, "toi ")] {
            let (field, other) = (TextField::new("toi la "), TextField::new("other"));
            let mut s = Scenario::measuring(
                move || {
                    div()
                        .child(text_input(&field).width(200.0).height(20.0))
                        .child(text_input(&other).width(200.0).height(20.0))
                        .child(div().width(200.0).height(20.0).on_click(|_| {}))
                        .into_element()
                },
                300,
                100,
                1.0,
            )
            .expect("scenario");
            s.settle().expect("mount");
            s.act("caret", || {
                field.focus.focus();
                field.edit.update(|e| {
                    e.place(from, false);
                    e.place(7, true);
                });
            });
            s.settle().expect("focused");
            s.compose("việt");
            s.settle().expect("composing");
            let run = s.ime_target().expect("a target");
            match then {
                ClickBefore => {
                    s.click(1.0, 10.0);
                }
                ClickOther => {
                    s.click(1.0, 30.0);
                }
                ClickButton => {
                    s.click(1.0, 50.0);
                }
                Tab => {
                    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
                }
                TapBefore => {
                    for phase in [gui::TouchPhase::Started, gui::TouchPhase::Ended] {
                        s.send(gui::window::Input::Touch(gui::TouchEvent::for_test(
                            1,
                            gui::PointerKind::Touch,
                            phase,
                            1.0,
                            10.0,
                        )));
                    }
                }
            }
            s.settle().expect("settled");
            let now = s.ime_target();
            let (value, caret, composing) = s.read(|| {
                field
                    .edit
                    .with(|e| (e.text().to_owned(), e.caret, e.preedit().is_some()))
            });
            assert_eq!(value, format!("{before}việt"), "{then:?}");
            assert!(!composing, "{then:?}");
            if matches!(then, ClickBefore | TapBefore) {
                assert_eq!(caret, 0, "{then:?}: the caret goes to the press");
                assert_ne!(now, Some(run), "the input method starts afresh");
            }
            assert_eq!(s.read(|| other.text()), "other");
            s.act("undo", || {
                field.edit.update(|e| {
                    e.undo();
                });
            });
            assert_eq!(field.text(), "toi la ", "{then:?}: undone at once");
        }
    }
}

/// The keys every text field of a Mac takes with Control held.
#[cfg(target_os = "macos")]
#[test]
fn controls_editing_keys_work_as_in_a_macs_fields() {
    const TEXT: &str = "one two\nthree four\nfive";
    let field = TextField::new(TEXT);
    let mut s = Scenario::measuring(
        move || text_input(&field).multiline().width(300.0).height(90.0).into_element(),
        320,
        100,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    s.act("focus", || field.focus.focus());
    let control = |shift| gui::Modifiers::default().control(true).shift(shift);
    // The caret at the "e" of "three", then the key.
    let mut after = |c: char, shift: bool| {
        s.act("caret", || {
            field.set_text(TEXT);
            field.edit.update(|e| e.place(11, false));
        });
        s.settle().expect("placed");
        s.shortcut(c, control(shift));
        s.settle().expect("typed");
        s.read(|| field.edit.with(|e| (e.text().to_owned(), e.anchor, e.caret)))
    };
    let moved = |to: usize| (TEXT.to_owned(), to, to);
    assert_eq!(after('a', false), moved(8), "to the paragraph's start");
    assert_eq!(after('e', false), moved(18), "to its end");
    assert_eq!(after('b', false), moved(10));
    assert_eq!(after('f', false), moved(12));
    assert_eq!(after('A', true), (TEXT.to_owned(), 11, 8), "with Shift, selecting");
    assert_eq!(after('h', false).0, "one two\nthee four\nfive");
    assert_eq!(after('d', false).0, "one two\nthre four\nfive");
    assert_eq!(after('k', false).0, "one two\nthr\nfive", "to the paragraph's end");
    s.shortcut('k', control(false));
    s.settle().expect("typed");
    assert_eq!(field.text(), "one two\nthrfive", "then the line break");
    s.act("up", || field.edit.update(|e| e.place(9, false)));
    s.settle().expect("placed");
    s.shortcut('p', control(false));
    s.settle().expect("typed");
    assert!(s.read(|| field.edit.with(|e| e.caret)) <= 7, "a line up");
    s.shortcut('n', control(false));
    s.settle().expect("typed");
    assert!(s.read(|| field.edit.with(|e| e.caret)) >= 8, "and down");
}

/// Tab into a one-line field selects its text; a press or the app's own
/// focus leaves the caret alone, and so does Tab into a text area.
#[test]
fn tab_into_a_field_selects_its_text() {
    let (first, line, area) = (TextField::new(""), TextField::new("hello"), TextField::new("a\nb"));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(text_input(&first).width(200.0).height(20.0))
                .child(text_input(&line).width(200.0).height(20.0))
                .child(text_input(&area).multiline().width(200.0).height(40.0))
                .into_element()
        },
        300,
        100,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    let selected = |s: &mut Scenario, f: TextField| s.read(|| f.edit.with(|e| e.selection()));
    s.act("focus", || line.focus.focus());
    s.settle().expect("focused");
    let (from, to) = selected(&mut s, line);
    assert_eq!(from, to, "the app gave it focus");
    s.act("focus", || first.focus.focus());
    s.settle().expect("focused");
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle().expect("tabbed");
    assert_eq!(selected(&mut s, line), (0, 5));
    s.type_text("x");
    s.settle().expect("typed");
    assert_eq!(line.text(), "x", "typed over");
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle().expect("tabbed");
    let (from, to) = selected(&mut s, area);
    assert_eq!(from, to, "a text area keeps its caret");
}

/// A password is typed by keys alone, so it takes no input method, yet a
/// phone must know to bring up its keyboard; a read-only one brings none.
#[test]
fn a_password_wants_a_keyboard_and_no_input_method() {
    let field = TextField::new("");
    let read_only = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            text_input(&field)
                .input_type(InputType::Password)
                .read_only(move || read_only.get())
                .into_element()
        },
        320,
        100,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    assert!(s.ime_target().is_none(), "nothing has focus");
    s.act("focus", || field.focus.focus());
    s.settle().expect("focused");
    assert_eq!(s.ime_target().map(|t| t.composes), Some(false));
    s.act("lock", || read_only.set(true));
    s.settle().expect("locked");
    assert!(s.ime_target().is_none());
}

#[test]
fn generated_mode_and_key_dispatch_match_the_text_model() {
    gui::testing::run_seeded(4, &[], mode_steps);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DuringKey {
    Blur,
    RemoveField,
    RemoveParent,
    FocusOther,
    TabFromOther,
    RemoveButton,
}

fn check_key_path(edit: DuringKey) {
    use DuringKey::*;
    let field = TextField::new("a");
    let other = TextField::new("b");
    let after = gui::FocusHandle::new();
    let removed = Signal::new(false);
    let calls = Signal::new(Vec::new());
    let record = move |name: &'static str| {
        calls.update(|v| v.push(name));
        false
    };
    let mut s = Scenario::measuring(
        move || {
            let handler = move |_: &gui::KeyEvent| {
                record("target");
                match edit {
                    Blur => field.focus.blur(),
                    FocusOther | TabFromOther => other.focus.focus(),
                    _ => removed.set(true),
                }
                false
            };
            let root = div()
                .on_key_down(move |_| record("floor"))
                .on_window_key(move |_| record("window"));
            let parent = gui::component::show(
                move || edit != RemoveParent || !removed.get(),
                move || {
                    div()
                        .key(1)
                        .on_key_down(move |_| record("parent"))
                        .child(gui::component::dynamic_view(
                            move || removed.get(),
                            move |&gone| {
                                if gone {
                                    div()
                                        .key(4)
                                        .focusable()
                                        .on_key_down(move |_| record("replacement"))
                                        .on_click(move |_| {
                                            record("replacement click");
                                        })
                                        .into_element()
                                } else if edit == RemoveButton {
                                    div()
                                        .key(3)
                                        .role(gui::Role::Button)
                                        .track_focus(field.focus)
                                        .on_key_down(handler)
                                        .on_click(move |_| {
                                            record("button click");
                                        })
                                        .into_element()
                                } else {
                                    text_input(&field).key(3).on_key_down(handler).into_element()
                                }
                            },
                        ))
                },
            );
            root.child(parent)
                .child(
                    div()
                        .key(2)
                        .on_key_down(move |_| record("other parent"))
                        .child(text_input(&other)),
                )
                .child(div().key(5).track_focus(after))
                .into_element()
        },
        320,
        160,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    s.act("focus", || field.focus.focus());
    let key = match edit {
        TabFromOther => gui::NamedKey::Tab,
        RemoveButton => gui::NamedKey::Enter,
        _ => gui::NamedKey::Escape,
    };
    s.press(key, Default::default());
    let expected = match edit {
        TabFromOther => vec!["target"],
        RemoveParent => vec!["target", "floor", "window"],
        _ => vec!["target", "parent", "floor", "window"],
    };
    assert_eq!(calls.get_untracked(), expected, "{edit:?}");
    if edit == TabFromOther {
        assert!(s.read(|| after.is_focused()));
    }
    assert_eq!(field.text(), "a");
    assert_eq!(other.text(), "b");
}

#[test]
fn captured_key_path_skips_removed_nodes_and_keeps_surviving_ancestors() {
    use DuringKey::*;
    for edit in [Blur, RemoveField, RemoveParent, FocusOther, TabFromOther, RemoveButton] {
        check_key_path(edit);
    }
}

#[test]
fn blur_on_escape_still_dismisses_the_dialog() {
    let open = Signal::new(true);
    let field = TextField::new("a");
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::component::show(
                    move || open.get(),
                    move || {
                        gui::deferred(
                            gui::Positioning::Fill,
                            div()
                                .layer(
                                    gui::Layer::new()
                                        .modal(true)
                                        .dismiss(gui::DismissPolicy::NONE.escape(true))
                                        .on_dismiss(move |_| {
                                            open.set(false);
                                            gui::Dismiss::Close
                                        }),
                                )
                                .child(text_input(&field).on_key_down(move |_| {
                                    field.focus.blur();
                                    false
                                })),
                        )
                    },
                ))
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    s.act("focus", || field.focus.focus());
    s.press(gui::NamedKey::Escape, Default::default());
    s.settle().expect("dismiss");
    assert!(s.open_layers().is_empty());
    assert_eq!(field.text(), "a");
}

#[test]
fn keydown_cannot_edit_a_locked_removed_or_newly_focused_field() {
    for action in 0..3 {
        for repeat in [false, true] {
            let original = TextField::new("a");
            let other = TextField::new("b");
            let lock = Signal::new(false);
            let shown = Signal::new(true);
            let mut s = Scenario::measuring(
                move || {
                    div()
                        .child(gui::component::show(
                            move || shown.get(),
                            move || {
                                text_input(&original)
                                    .key(1)
                                    .read_only(move || lock.get())
                                    .on_key_down(move |_| {
                                        match action {
                                            0 => lock.set(true),
                                            1 => other.focus.focus(),
                                            _ => shown.set(false),
                                        }
                                        false
                                    })
                            },
                        ))
                        .child(text_input(&other).key(2))
                        .into_element()
                },
                200,
                100,
                1.0,
            )
            .expect("scenario");
            s.settle().expect("mount");
            s.act("focus", || original.focus.focus());
            let mut key =
                gui::KeyEvent::for_test(gui::Key::Character("x".into()), Some("x".into()), Default::default());
            key.repeat = repeat;
            s.send(gui::window::Input::Key(key));
            assert_eq!(original.text(), "a", "action {action}, repeat {repeat}");
            assert_eq!(other.text(), "b");
        }
    }
}

#[test]
fn set_value_immediately_after_lock_is_refused() {
    let field = TextField::new("old");
    let mode = Signal::new(0);
    let mut s = scene(mode, field, 0);
    s.settle().expect("mount");
    let tree = gui::access::tree(s.last(), None, 1.0, "page", &mut gui::text::TextSystem::new());
    let target = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == gui::Role::TextInput)
        .expect("input")
        .0;
    s.act("lock", || mode.set(1));
    s.send(gui::window::Input::Act(accesskit::ActionRequest {
        action: accesskit::Action::SetValue,
        target_tree: accesskit::TreeId::ROOT,
        target_node: target,
        data: Some(accesskit::ActionData::Value("new".into())),
    }));
    assert_eq!(field.text(), "old");
}

fn mode_steps(seed: u64) {
    let mut rng = gui::testing::Rng::new(seed);
    for _ in 0..4 {
        check_key_path(match rng.below(3) {
            0 => DuringKey::RemoveParent,
            1 => DuringKey::RemoveField,
            _ => DuringKey::FocusOther,
        });
    }
    let state = Signal::new(0_u64);
    let during_key = Signal::new(None);
    let field = TextField::new("");
    let mut s = Scenario::measuring(
        move || {
            text_input(&field)
                .named("field")
                .read_only(move || state.get() & 1 != 0)
                .on_key_down(move |_| {
                    if let Some(mode) = during_key.get_untracked() {
                        state.set(mode);
                    }
                    false
                })
                .multiline_when(move || state.get() & 2 != 0)
                .placeholder(move || state.get().to_string())
                .input_type(move || {
                    if state.get() & 4 != 0 {
                        InputType::Password
                    } else {
                        InputType::Text
                    }
                })
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    s.settle().expect("mount");
    s.act("focus", || field.focus.focus());
    let mut expected = String::new();
    for _ in 0..48 {
        let before = rng.below(8);
        let during = (rng.below(2) == 0).then(|| rng.below(8));
        let mode = during.unwrap_or(before);
        s.act("mode", || {
            state.set(before);
            during_key.set(during);
        });
        if rng.below(2) == 0 {
            s.type_text("x");
            if mode & 1 == 0 {
                expected.push('x');
            }
        } else {
            s.press(gui::NamedKey::Enter, gui::Modifiers::default());
            if mode & 3 == 2 {
                expected.push('\n');
            }
        }
        s.settle().expect("step");
        assert_eq!(field.text(), expected);
        let gui::layout::Content::Input {
            mode: actual,
            placeholder,
            multiline,
            ..
        } = &node(&s).content
        else {
            panic!("missing input");
        };
        assert_eq!(actual.read_only, mode & 1 != 0);
        assert_eq!(*multiline, mode & 2 != 0);
        assert_eq!(actual.input_type == InputType::Password, mode & 4 != 0);
        assert_eq!(**placeholder, *mode.to_string());
    }
    // A deliberately stale mode in an otherwise identical frame must be detected.
    let original = node(&s);
    let mut stale = original.clone();
    if let gui::layout::Content::Input { mode, .. } = &mut stale.content {
        mode.read_only = !mode.read_only;
    }
    assert!(!gui::inspect::diff(std::slice::from_ref(original), &[stale]).is_empty());
}
