//! R7-FIX: focus starting point (197), AT label activation (206), disposed list state (37).
use accesskit::{Action, ActionRequest, Role, TreeId};
use gui::component::show;
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::{FocusHandle, Modifiers, NamedKey, Scenario, ScenarioError, Signal, div, text};

#[test]
fn moved_blurred_and_removed() -> Result<(), ScenarioError> {
    let [a, b, c, d] = [(); 4].map(|_| FocusHandle::new());
    let present = Signal::new(true);
    let stop = |h| div().track_focus(h).tab_stop(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(stop(a))
                .child(stop(b))
                .child(show(move || present.get(), move || div().child(stop(c))))
                .child(stop(d))
                .into_element()
        },
        200,
        100,
        1.0,
    )?;
    s.settle()?;
    s.act("focus A", || a.focus());
    s.settle()?;
    s.act("move, blur and remove", || {
        c.focus();
        c.blur();
        present.set(false);
    });
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(d.id()));
    Ok(())
}

#[test]
fn two_rows_removed() -> Result<(), ScenarioError> {
    let handles = [(); 4].map(|_| FocusHandle::new());
    let rows = Signal::new(vec![0usize, 1, 2, 3]);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::component::each(
                    move || rows.get(),
                    |i| *i,
                    move |row| {
                        div()
                            .track_focus(handles.get(row.key()).copied().expect("generated key"))
                            .tab_stop(true)
                    },
                ))
                .into_element()
        },
        200,
        100,
        1.0,
    )?;
    s.settle()?;
    s.act("focus third", || handles[2].focus());
    s.settle()?;
    s.act("delete middle two", || rows.set(vec![0, 3]));
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(handles[3].id()));
    Ok(())
}

#[test]
fn focusable_label() -> Result<(), ScenarioError> {
    let mut results = Vec::new();
    for pointer in [true, false] {
        let target = gui::NodeRef::new();
        let label = FocusHandle::new();
        let calls = Signal::new(Vec::new());
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        div()
                            .role(Role::Label)
                            .aria_label("Name")
                            .track_focus(label)
                            .label_for(target)
                            .on_click(move |_| calls.update(|v| v.push(label.is_focused())))
                            .child(text("Name")),
                    )
                    .child(div().node_ref(target).on_click(move |_| calls.update(|v| v.push(true))))
                    .into_element()
            },
            200,
            100,
            1.0,
        )?;
        s.settle()?;
        if pointer {
            s.click_text("Name")?;
        } else {
            let tree = gui::access::tree(s.last(), None, 1.0, "test", &mut gui::text::TextSystem::new());
            let id = tree
                .nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Name"))
                .expect("label")
                .0;
            s.send(gui::window::Input::Act(ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: id,
                data: None,
            }));
        }
        s.settle()?;
        results.push(calls.get_untracked());
    }
    assert_eq!(results, [vec![true, true], vec![true, true]]);
    Ok(())
}

#[test]
fn tab_resumes_after_blur_or_removal() -> Result<(), ScenarioError> {
    for seed in gui::testing::seeds(8, &[]) {
        let mut rng = gui::testing::Rng::new(seed);
        let [a, b, c] = [(); 3].map(|_| FocusHandle::new());
        let present = Signal::new(true);
        let stop = |h| div().track_focus(h).tab_stop(true);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .tab_children_reversed(seed.is_multiple_of(2))
                    .child(stop(a))
                    .child(show(move || present.get(), move || stop(b)))
                    .child(stop(c))
                    .into_element()
            },
            200,
            100,
            1.0,
        )?;
        s.check_cold(true);
        for _ in 0..8 {
            let remove = rng.below(2) == 0;
            let shift = rng.below(2) == 0;
            s.act("mount middle", || present.set(true));
            s.settle()?;
            if !remove && rng.below(2) == 0 {
                s.act("focus and blur", || {
                    b.focus();
                    b.blur();
                });
            } else {
                s.act("focus middle", || b.focus());
                s.settle()?;
                s.act("lose focus", || if remove { present.set(false) } else { b.blur() });
            }
            s.settle()?;
            s.press(
                NamedKey::Tab,
                Modifiers {
                    shift,
                    ..Default::default()
                },
            );
            s.settle()?;
            assert_eq!(
                s.read(gui::focus::focused),
                Some(if shift ^ seed.is_multiple_of(2) { a } else { c }.id()),
                "seed {seed}"
            );
        }
    }
    Ok(())
}

#[test]
fn generated_removals_collapse_to_a_surviving_neighbour() -> Result<(), ScenarioError> {
    for seed in gui::testing::seeds(4, &[]) {
        let mut rng = gui::testing::Rng::new(seed);
        let handles = [(); 9].map(|_| FocusHandle::new());
        let handle = move |key: usize| *handles.get(key).expect("bounded row key");
        let rows = Signal::new((0..8).collect::<Vec<usize>>());
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(gui::component::each(
                        move || rows.get(),
                        |key| *key,
                        move |row| div().child(div().track_focus(handle(row.key())).tab_stop(true)),
                    ))
                    .into_element()
            },
            240,
            160,
            1.0,
        )?;
        s.check_cold(true);
        for step in 0..12 {
            let all = (0..8).collect::<Vec<usize>>();
            let first = rng.index(5);
            let last = first + if rng.below(2) == 0 { 1 } else { 2 };
            let target = *rng.pick(&[first, last]).expect("focused row");
            let replace = rng.below(2) == 0;
            let back = rng.below(2) == 0;
            let mut kept: Vec<_> = all
                .iter()
                .copied()
                .filter(|key| !(first..=last).contains(key))
                .collect();
            if replace && first == 0 {
                kept.insert(0, 8);
            } else if replace {
                *kept
                    .iter_mut()
                    .find(|key| **key == first - 1)
                    .expect("previous sibling") = 8;
            }
            // Locate the boundary from the two row sequences, independently of frame IDs.
            let left = all.iter().take(target).rev().find(|key| kept.contains(key));
            let gap = if let Some(left) = left {
                kept.iter().position(|key| key == left).expect("live predecessor") + 1
            } else {
                let right = all
                    .iter()
                    .skip(target + 1)
                    .find(|key| kept.contains(key))
                    .expect("surviving successor");
                kept.iter().position(|key| key == right).expect("live successor")
            };
            let at = if back {
                gap.checked_sub(1).unwrap_or(kept.len() - 1)
            } else {
                gap
            };
            let expected = *kept.get(at).expect("surviving neighbour");
            s.act("mount all rows", || rows.set(all));
            s.settle()?;
            s.act("focus first row", || handle(0).focus());
            s.settle()?;
            s.act("move, blur and remove adjacent rows", || {
                handle(target).focus();
                handle(target).blur();
                rows.set(kept);
            });
            s.settle()?;
            s.press(
                NamedKey::Tab,
                Modifiers {
                    shift: back,
                    ..Default::default()
                },
            );
            s.settle()?;
            assert_eq!(
                s.read(gui::focus::focused),
                Some(handle(expected).id()),
                "seed {seed} step {step}"
            );
        }
    }
    Ok(())
}

#[test]
fn label_capability_follows_the_live_carrier() -> Result<(), ScenarioError> {
    let target = gui::NodeRef::new();
    let carrier = Signal::new(Some(target));
    let disabled = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().role(Role::Label).label_for(target).aria_label("Choice"))
                .child(div().node_ref(carrier).disabled(disabled).on_click(|_| {}))
                .into_element()
        },
        200,
        100,
        1.0,
    )?;
    let mut cache = gui::access::Accessibility::default();
    let mut text = gui::text::TextSystem::new();
    for (present, blocked) in [
        (true, false),
        (true, true),
        (true, false),
        (false, false),
        (true, false),
    ] {
        s.act("set carrier", || {
            carrier.set(present.then_some(target));
            disabled.set(blocked);
        });
        s.settle()?;
        let delta = cache.update(s.last(), None, 1.0, "test", &mut text);
        let node = delta
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Choice"))
            .expect("changed label");
        assert_eq!(node.1.supports_action(Action::Click), present && !blocked);
    }
    Ok(())
}

#[test]
fn at_click_on_label_activates_control() -> Result<(), ScenarioError> {
    let target = gui::NodeRef::new();
    let focus = FocusHandle::new();
    let toggled = Signal::new(false);
    let input = gui::TextField::new("");
    let input_ref = gui::NodeRef::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .role(Role::Label)
                        .label_for(target)
                        .aria_label("Choice")
                        .child(text("Choice")),
                )
                .child(
                    div()
                        .node_ref(target)
                        .track_focus(focus)
                        .role(Role::CheckBox)
                        .on_click(move |_| toggled.update(|v| *v = !*v)),
                )
                .child(div().role(Role::Label).label_for(input_ref).aria_label("Name"))
                .child(gui::text_input(&input).node_ref(input_ref))
                .into_element()
        },
        200,
        100,
        1.0,
    )?;
    s.settle()?;
    let tree = gui::access::tree(s.last(), None, 1.0, "test", &mut gui::text::TextSystem::new());
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::Label && n.label() == Some("Choice"))
        .ok_or_else(|| ScenarioError::TextNotFound("Choice".to_owned()))?;
    assert!(node.supports_action(Action::Click));
    let mut expected = false;
    let mut rng = gui::testing::Rng::new(206);
    for step in 0..12 {
        if step == 0 || rng.below(2) == 0 {
            s.send(gui::window::Input::Act(ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: *id,
                data: None,
            }));
        } else {
            let (x, y) = s.locate("Choice")?;
            s.click(x, y);
        }
        s.settle()?;
        expected = !expected;
        assert_eq!(toggled.get_untracked(), expected);
        assert!(s.read(|| focus.is_focused()));
    }
    let (id, _) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Name"))
        .ok_or_else(|| ScenarioError::TextNotFound("Name".to_owned()))?;
    s.send(gui::window::Input::Act(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: *id,
        data: None,
    }));
    s.type_text("Ada");
    s.settle()?;
    assert_eq!(input.text(), "Ada");
    Ok(())
}

#[test]
fn disposed_mounted_list_goes_inert() -> Result<(), ScenarioError> {
    for seed in gui::testing::seeds(4, &[]) {
        let mut rng = gui::testing::Rng::new(seed);
        let list = ListState::new(20.0);
        let mut s = Scenario::measuring(
            move || {
                virtual_each(
                    &list,
                    || 100,
                    |i| i,
                    |r| text(format!("Row {}", r.key())).into_element(),
                )
                .size(100.0)
                .into_element()
            },
            100,
            100,
            1.0,
        )?;
        s.check_cold(true);
        s.settle()?;
        assert!(s.locate("Row 0").is_ok());
        for _ in 0..rng.below(5) {
            let row = rng.below(95);
            s.act("scroll", || list.scroll_to_row(row));
            s.settle()?;
        }
        s.act("dispose list", || {
            if seed.is_multiple_of(2) {
                gui::reactive::batch(|| list.dispose());
            } else {
                list.dispose();
            }
        });
        s.settle()?;
        for row in 0..100 {
            assert!(s.locate(&format!("Row {row}")).is_err(), "seed {seed}");
        }
    }
    Ok(())
}
