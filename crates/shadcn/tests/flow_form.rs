use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, ScenarioError, Signal};

#[test]
fn range_restyle_in_field_and_group_wrappers() -> Result<(), ScenarioError> {
    for wrapper in 0..4 {
        let hint = Signal::new(false);
        let orientation = Signal::new(shadcn::FieldOrientation::Responsive);
        let mut scene = Scenario::measuring(
            move || {
                let child = gui::component::show(move || hint.get(), || gui::text("conditional hint"));
                match wrapper {
                    0 => shadcn::field(shadcn::FieldOrientation::Responsive, false)
                        .child(gui::text("Email"))
                        .child(child)
                        .into_element(),
                    1 => shadcn::field(move || orientation.get(), false)
                        .child(gui::text("Email"))
                        .child(child)
                        .into_element(),
                    2 => shadcn::button_group(
                        shadcn::Orientation::Horizontal,
                        [gui::text("Email").into_element(), child.into_element()],
                    )
                    .into_element(),
                    _ => shadcn::input_group_content(gui::div().child("Email"))
                        .addon(shadcn::input_group_addon(shadcn::InputGroupAlign::InlineEnd).child(child))
                        .into_element(),
                }
            },
            320,
            100,
            1.0,
        )?;
        scene.settle()?;
        assert!(scene.locate("conditional hint").is_err());
        scene.act("show hint", || hint.set(true));
        scene.settle()?;
        assert!(scene.locate("conditional hint").is_ok());
        scene.act("hide hint", || hint.set(false));
        scene.settle()?;
        assert!(scene.locate("conditional hint").is_err());
    }
    Ok(())
}

#[test]
fn switching_a_focused_input_to_readonly_blocks_the_next_edit() -> Result<(), ScenarioError> {
    let value = Signal::new(String::new());
    let readonly = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            shadcn::input()
                .model(value)
                .read_only(move || readonly.get())
                .into_element()
        },
        320,
        120,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    s.type_text("a");
    s.settle()?;
    assert_eq!(value.get_untracked(), "a");
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some());
    s.act("switch to read-only", || readonly.set(true));
    s.settle()?;
    s.type_text("b");
    s.settle()?;
    assert_eq!(value.get_untracked(), "a");
    assert_eq!(s.read(gui::focus::focused), focused);
    s.act("allow editing", || readonly.set(false));
    s.settle()?;
    s.type_text("c");
    s.settle()?;
    assert_eq!(value.get_untracked(), "ac");
    Ok(())
}

fn live_field() -> Result<(Scenario, Signal<bool>), ScenarioError> {
    use shadcn::FieldOrientation;
    let horizontal = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let changed = move || horizontal.get();
                shadcn::field(
                    move || {
                        if changed() {
                            FieldOrientation::Responsive
                        } else {
                            FieldOrientation::Vertical
                        }
                    },
                    changed,
                )
                .width(300.0)
                .child(shadcn::form_label(
                    move || if changed() { "Family name" } else { "Name" },
                    changed,
                ))
                .child(shadcn::input().named("edit").width(80.0))
                .child(gui::div().named("witness").width(70.0).child("X"))
                .child(
                    shadcn::field_description(move || if changed() { "New " } else { "Old " })
                        .link(move || if changed() { "help" } else { "hint" }),
                )
                .child(shadcn::field_error(move || {
                    if changed() { vec!["Required".into()] } else { vec![] }
                }))
            })
            .into_element()
        },
        500,
        200,
        1.0,
    )?;
    s.settle()?;
    Ok((s, horizontal))
}

#[test]
fn field_validation_and_rich_description_follow_the_focused_editor() -> Result<(), ScenarioError> {
    let (mut s, horizontal) = live_field()?;
    click_control(&mut s, "edit")?;
    let focus = s.read(gui::focus::focused);
    assert!(focus.is_some());
    s.locate("Old hint")?;
    s.act("update the mounted field", || horizontal.set(true));
    s.settle()?;
    s.locate("Family name")?;
    s.locate("New help")?;
    s.locate("Required")?;
    assert_eq!(s.read(gui::focus::focused), focus);
    s.act("clear validation", || horizontal.set(false));
    s.settle()?;
    assert!(s.locate("Required").is_err());
    Ok(())
}

#[test]
fn field_parts_follow_validation_text_and_orientation_in_place() -> Result<(), ScenarioError> {
    let (mut s, horizontal) = live_field()?;
    click_control(&mut s, "edit")?;
    let focus = s.read(gui::focus::focused);
    let width = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("witness"))
            .expect("field child")
            .bounds(gui::inspect::OUTSIDE)
            .width
    };
    assert_eq!(width(&s), 70.0);
    s.act("change to responsive", || horizontal.set(true));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), focus);
    assert!(width(&s) < 35.0, "responsive child still {} px wide", width(&s));
    s.act("restore vertical field", || horizontal.set(false));
    s.settle()?;
    assert_eq!(width(&s), 70.0);
    Ok(())
}

#[test]
fn a_radio_label_activates_once_and_follows_the_current_control() -> Result<(), ScenarioError> {
    let generation = Signal::new(1);
    let disabled = Signal::new(false);
    let chosen = Signal::new(None::<String>);
    let changes = Signal::new(0usize);
    let inner = Signal::new(0usize);
    let mut s = Scenario::measuring(
        move || {
            gui::component::dynamic_view(
                move || generation.get(),
                move |g| {
                    shadcn::radio_group()
                        .model(chosen)
                        .on_change(move |_| changes.update(|n| *n += 1))
                        .disabled(disabled)
                        .item(format!("option {g}"), move |control, pair| {
                            gui::row(|lay| {
                                lay.hug(control);
                                lay.hug(
                                    pair.label(
                                        gui::div().child("Choose").child(
                                            gui::div()
                                                .role(gui::Role::Button)
                                                .focusable()
                                                .child("Details")
                                                .on_click(move |_| inner.update(|n| *n += 1)),
                                        ),
                                    ),
                                );
                            })
                        })
                },
            )
            .into_element()
        },
        300,
        200,
        1.0,
    )?;
    s.settle()?;
    let (x, y) = s.locate("Choose")?;
    s.click(x, y);
    s.settle()?;
    assert_eq!(chosen.get_untracked().as_deref(), Some("option 1"));
    assert_eq!(changes.get_untracked(), 1);
    s.click_text("Details")?;
    s.settle()?;
    assert_eq!(inner.get_untracked(), 1);
    assert_eq!(changes.get_untracked(), 1);
    s.act("disable group", || disabled.set(true));
    s.settle()?;
    let (x, y) = s.locate("Choose")?;
    s.click(x, y);
    s.settle()?;
    assert_eq!(changes.get_untracked(), 1);
    s.act("replace radio", || {
        disabled.set(false);
        generation.set(2);
    });
    s.settle()?;
    s.click_text("Choose")?;
    s.settle()?;
    assert_eq!(chosen.get_untracked().as_deref(), Some("option 2"));
    assert_eq!(changes.get_untracked(), 2);
    Ok(())
}

#[test]
fn validate_then_submit_the_completed_form() -> Result<(), ScenarioError> {
    let selected = Signal::new(None::<String>);
    let searched = Signal::new(None::<String>);
    let agreed = Signal::new(false);
    let day = Signal::new(None::<shadcn::CalendarDate>);
    let sent = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let checks = shadcn::Checks::new(false, shadcn::OnChange::Recheck);
                let name = shadcn::FormField::new(gui::TextField::new(""), checks, |v: &String| {
                    shadcn::form::required(v, "Enter a name")
                });
                let role = shadcn::FormField::new(selected, checks, |v: &Option<String>| {
                    shadcn::form::required(v.as_deref().unwrap_or_default(), "Choose a role")
                });
                let tool = shadcn::FormField::new(searched, checks, |v: &Option<String>| {
                    shadcn::form::required(v.as_deref().unwrap_or_default(), "Choose a tool")
                });
                let terms =
                    shadcn::FormField::new(
                        agreed,
                        checks,
                        |v: &bool| if *v { vec![] } else { vec!["Accept terms".into()] },
                    );
                let date = shadcn::FormField::new(day, checks, |v: &Option<shadcn::CalendarDate>| {
                    if v.is_some() {
                        vec![]
                    } else {
                        vec!["Choose a date".into()]
                    }
                });
                let items = std::sync::Arc::new(vec![shadcn::CommandSection::group(
                    None,
                    [shadcn::CommandItem::new("Rust")],
                )]);
                gui::column(|lay| {
                    lay.hug(shadcn::form_control(
                        shadcn::input().field(name.control()).named("name"),
                        move || name.invalid(),
                    ));
                    lay.hug(shadcn::field_error(move || name.errors()).into_element());
                    lay.hug(shadcn::select(selected, |scope| {
                        vec![
                            scope.value("Role"),
                            scope
                                .content(|list| vec![list.item("writer", "Writer").finish()])
                                .finish(),
                        ]
                    }));
                    lay.hug(
                        shadcn::combobox(
                            gui::div().child("Tool"),
                            shadcn::combobox_list(
                                "Search tools",
                                shadcn::combobox_items(items, |item, row, _indicator| row.child(item.value.clone())),
                            ),
                        )
                        .model(searched),
                    );
                    let consent = shadcn::ControlLabel::new();
                    lay.hug(shadcn::form_control(
                        shadcn::checkbox().model(agreed).class(move |d| consent.control(d)),
                        move || terms.invalid(),
                    ));
                    lay.hug(consent.label(shadcn::label("Accept the terms")));
                    lay.hug(shadcn::date_picker(day));
                    lay.hug(gui::div().focusable().child("Submit").on_click(move |_| {
                        sent.set(shadcn::form_submit(&[&name, &role, &tool, &terms, &date]));
                    }));
                })
            })
            .into_element()
        },
        600,
        600,
        1.0,
    )?;
    s.settle()?;
    s.click_text("Submit")?;
    s.settle()?;
    assert!(!sent.get_untracked());
    s.locate("Enter a name")?;
    click_control(&mut s, "name")?;
    s.type_text("Ada");
    s.settle()?;
    assert!(s.locate("Enter a name").is_err());
    s.click_text("Role")?;
    s.settle()?;
    s.click_text("Writer")?;
    s.settle()?;
    s.click_text("Tool")?;
    s.settle()?;
    s.click_text("Rust")?;
    s.settle()?;
    s.click_text("Accept the terms")?;
    s.settle()?;
    assert!(agreed.get_untracked());
    let trigger = s.locate("Pick a date")?;
    let parent = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("popover"))
        .expect("date picker");
    let b = parent.bounds(gui::inspect::OUTSIDE);
    s.click(b.x + b.width / 2.0, trigger.1);
    s.settle()?;
    s.click_text("12")?;
    s.settle()?;
    s.click_text("Submit")?;
    s.settle()?;
    assert!(sent.get_untracked());
    assert_eq!(selected.get_untracked().as_deref(), Some("writer"));
    assert_eq!(searched.get_untracked().as_deref(), Some("Rust"));
    assert_eq!(day.get_untracked().map(|d| d.day()), Some(12));
    Ok(())
}

#[test]
fn a_focused_form_repaints_the_same_editor_when_the_scheme_changes() -> Result<(), ScenarioError> {
    let theme = shadcn::use_theme();
    let value = Signal::new(String::from("draft"));
    let mut s = Scenario::measuring(move || shadcn::input().model(value).into_element(), 320, 100, 1.0)?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let editor = |s: &Scenario| {
        let n = s.last().nodes.iter().find(|n| n.name == Some("input")).expect("input");
        (n.id, n.look.border_color)
    };
    let (id, before) = editor(&s);
    let focus = s.read(gui::focus::focused);
    s.act("switch scheme", || theme.update(|t| t.scheme = t.scheme.toggled()));
    s.settle()?;
    let (after_id, after) = editor(&s);
    assert_eq!(id, after_id);
    assert_ne!(before, after);
    assert_eq!(after, Some(theme.color(shadcn::theme::ColorRole::Ring)));
    assert_eq!(s.read(gui::focus::focused), focus);
    assert_eq!(value.get_untracked(), "draft");
    Ok(())
}

#[test]
fn moving_an_addon_preserves_the_focused_editor_and_its_text() -> Result<(), ScenarioError> {
    use shadcn::InputGroupAlign;
    let side = Signal::new(InputGroupAlign::InlineStart);
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let editor = gui::TextField::new("abc");
                shadcn::input_group(shadcn::input_group_input(&editor))
                    .width(280.0)
                    .addon(shadcn::input_group_addon(side).child("USD"))
            })
            .into_element()
        },
        350,
        180,
        1.0,
    )?;
    s.settle()?;
    click_control(&mut s, "input-group-control")?;
    let focus = s.read(gui::focus::focused);
    assert!(focus.is_some());
    let field = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("input-group-control"))
            .expect("control")
            .bounds(gui::inspect::OUTSIDE)
    };
    assert!(s.locate("USD")?.0 < field(&s).x);
    s.act("move suffix behind the field", || side.set(InputGroupAlign::InlineEnd));
    s.settle()?;
    assert!(s.locate("USD")?.0 > field(&s).x + field(&s).width);
    s.act("move suffix below the field", || side.set(InputGroupAlign::BlockEnd));
    s.settle()?;
    assert!(s.locate("USD")?.1 > field(&s).y + field(&s).height);
    assert_eq!(s.read(gui::focus::focused), focus);
    s.locate("abc")?;
    Ok(())
}

#[test]
fn removing_a_reordered_duplicate_tag_uses_its_current_position() -> Result<(), ScenarioError> {
    let tags = Signal::new(vec!["A".to_owned(), "A".to_owned(), "B".to_owned()]);
    let mut s = Scenario::measuring(
        move || {
            shadcn::tags_input(shadcn::tags_input_input())
                .model(tags)
                .duplicate(true)
                .into_element()
        },
        420,
        160,
        1.0,
    )?;
    s.settle()?;
    let buttons = |s: &Scenario| {
        s.last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("tags-input-item-delete"))
            .map(|n| (n.id, n.bounds(gui::inspect::OUTSIDE)))
            .collect::<Vec<_>>()
    };
    let before = buttons(&s);
    assert_eq!(before.len(), 3);
    s.act("move B between duplicates", || {
        tags.set(vec!["A".into(), "B".into(), "A".into()])
    });
    s.settle()?;
    let after = buttons(&s);
    assert_eq!(
        after.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [before[0].0, before[2].0, before[1].0]
    );
    let (_, b) = after[2];
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle()?;
    assert_eq!(tags.get_untracked(), ["A", "B"]);
    Ok(())
}

#[test]
fn switching_the_direction_provider_turns_slider_placement_keys_and_drag() -> Result<(), ScenarioError> {
    let direction = Signal::new(gui::Direction::Ltr);
    let value = Signal::new(vec![25.0]);
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let scope = primitives::provide_direction(direction);
                scope.root(
                    gui::div()
                        .width(240.0)
                        .padding(16.0)
                        .child(shadcn::slider(shadcn::Orientation::Horizontal).model(value)),
                )
            })
            .into_element()
        },
        300,
        100,
        1.0,
    )?;
    s.settle()?;
    let node = |s: &Scenario, name| {
        let n = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .expect("slider part");
        (n.id, n.bounds(gui::inspect::OUTSIDE))
    };
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let focus = s.read(gui::focus::focused);
    assert!(focus.is_some());
    let (thumb_id, before) = node(&s, "slider-thumb");
    let (_, track) = node(&s, "slider-track");
    let middle = track.x + track.width / 2.0;
    assert!(before.x + before.width < middle);
    s.press(NamedKey::ArrowRight, Modifiers::default());
    s.settle()?;
    assert_eq!(value.get_untracked(), [26.0]);
    let counts = gui::component::stats();
    s.act("change provider to RTL", || direction.set(gui::Direction::Rtl));
    s.settle()?;
    let after = gui::component::stats();
    assert_eq!((after.setups, after.unmounts), (counts.setups, counts.unmounts));
    let (retained, rtl) = node(&s, "slider-thumb");
    assert_eq!(retained, thumb_id);
    assert_eq!(s.read(gui::focus::focused), focus);
    assert!(rtl.x > middle);
    s.press(NamedKey::ArrowRight, Modifiers::default());
    s.settle()?;
    assert_eq!(value.get_untracked(), [25.0]);
    let (_, thumb) = node(&s, "slider-thumb");
    let y = track.y + track.height / 2.0;
    s.drag((thumb.x + thumb.width / 2.0, y), (track.x + track.width / 4.0, y));
    s.settle()?;
    assert!(value.get_untracked()[0] > 70.0);
    let (retained, dragged) = node(&s, "slider-thumb");
    assert_eq!(retained, thumb_id);
    assert!(dragged.x + dragged.width < middle);
    Ok(())
}

fn click_control(s: &mut Scenario, name: &str) -> Result<(), ScenarioError> {
    let node = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .ok_or_else(|| ScenarioError::Unhandled(format!("missing form control {name}")))?;
    let b = node.bounds(gui::inspect::OUTSIDE);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle()?;
    Ok(())
}

fn controlled_bool(
    build: impl Fn(Signal<bool>, gui::Callback<bool>) -> gui::Element + Clone + 'static,
) -> Result<(), ScenarioError> {
    let shown = Signal::new(true);
    let requests = Signal::new(Vec::<bool>::new());
    let mut s = Scenario::measuring(
        move || {
            build(
                shown,
                gui::Callback::new(move |next| {
                    requests.update(|r| r.push(next));
                    shown.set(next);
                }),
            )
        },
        240,
        100,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert!(s.read(gui::focus::focused).is_some());
    s.press(NamedKey::Space, Modifiers::default());
    s.settle()?;
    assert_eq!(requests.get_untracked(), [false]);
    assert!(!shown.get_untracked());
    s.press(NamedKey::Space, Modifiers::default());
    s.settle()?;
    assert_eq!(requests.get_untracked(), [false, true]);
    assert!(shown.get_untracked());
    Ok(())
}

#[test]
fn caller_controlled_checkbox_emits_off_and_on_once() -> Result<(), ScenarioError> {
    controlled_bool(|shown, change| {
        shadcn::checkbox()
            .checked(move || shadcn::CheckedState::from(shown.get()))
            .on_change(change)
            .into_element()
    })
}

#[test]
fn caller_controlled_switch_emits_off_and_on_once() -> Result<(), ScenarioError> {
    controlled_bool(|shown, change| shadcn::switch().checked(shown).on_change(change).into_element())
}

#[test]
fn caller_controlled_toggle_emits_off_and_on_once() -> Result<(), ScenarioError> {
    controlled_bool(|shown, change| {
        shadcn::toggle(shadcn::ToggleVariant::Default, shadcn::ToggleSize::Default)
            .pressed(shown)
            .on_change(change)
            .into_element()
    })
}

#[test]
fn caller_controlled_native_select_emits_the_empty_option_once() -> Result<(), ScenarioError> {
    let shown = Signal::new(String::from("paid"));
    let requests = Signal::new(Vec::<String>::new());
    let mut s = Scenario::measuring(
        move || {
            shadcn::native_select(vec![
                shadcn::native_select_option("", "Any status"),
                shadcn::native_select_option("paid", "Paid"),
            ])
            .value(shown)
            .on_change(move |next: String| {
                requests.update(|r| r.push(next.clone()));
                shown.set(next);
            })
            .into_element()
        },
        240,
        100,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert!(s.read(gui::focus::focused).is_some());
    s.press(NamedKey::ArrowUp, Modifiers::default());
    s.settle()?;
    assert_eq!(requests.get_untracked(), [""]);
    assert!(shown.get_untracked().is_empty());
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle()?;
    assert_eq!(requests.get_untracked(), ["", "paid"]);
    Ok(())
}
