//! Work per edit at one mounted field, with and without 49 idle siblings.
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, ScenarioError, Signal};

fn interaction_counts(count: usize) -> Result<[(u64, u64, u64); 2], ScenarioError> {
    let first = Signal::new(String::new());
    let checked = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::column(|lay| {
                lay.hug(shadcn::input().model(first));
                lay.hug(shadcn::checkbox().model(checked));
                for _ in 1..count {
                    lay.hug(shadcn::input());
                }
            })
            .into_element()
        },
        500,
        2100,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let mut counts = [(0, 0, 0); 2];
    for (count, case) in counts.iter_mut().zip(["type", "toggle"]) {
        let before = gui::component::stats();
        if case == "type" {
            s.type_text("x");
        } else {
            s.press(NamedKey::Space, Modifiers::default());
        }
        let frame = s.frame(case)?;
        let after = gui::component::stats();
        assert!(after.setups >= before.setups && after.unmounts >= before.unmounts);
        *count = (
            after.setups.saturating_sub(before.setups),
            after.unmounts.saturating_sub(before.unmounts),
            frame.bindings,
        );
        s.settle()?;
        if case == "type" {
            assert_eq!(first.get_untracked(), "x");
            s.press(NamedKey::Tab, Modifiers::default());
            s.settle()?;
        } else {
            assert!(checked.get_untracked());
        }
    }
    Ok(counts)
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score reads the measured work")]
fn form_interactions() -> Result<(), ScenarioError> {
    let one = interaction_counts(1)?;
    let fifty = interaction_counts(50)?;
    assert_eq!(one, fifty, "idle sibling fields must do no work");
    for (case, (setups, unmounts, bindings)) in ["type", "toggle"].into_iter().zip(fifty) {
        println!("\nFORM-MEASURE {case}: setups {setups} unmounts {unmounts} bindings {bindings}");
    }
    Ok(())
}

fn combobox_highlight_counts(count: usize) -> Result<(u64, u64, u64), ScenarioError> {
    let value = Signal::new(Some(String::from("Option 0")));
    let items = std::sync::Arc::new(vec![shadcn::CommandSection::group(
        None,
        (0..count).map(|i| shadcn::CommandItem::new(format!("Option {i}"))),
    )]);
    let mut s = Scenario::measuring(
        move || {
            shadcn::combobox(
                gui::div().child("Choose"),
                shadcn::combobox_list(
                    "Find",
                    shadcn::combobox_items(items.clone(), |item, row, _| row.child(item.value.clone())),
                ),
            )
            .model(value)
            .into_element()
        },
        420,
        240,
        1.0,
    )?;
    s.settle()?;
    s.click_text("Choose")?;
    s.settle()?;
    s.press(NamedKey::Home, Modifiers::default());
    s.settle()?;
    let before = gui::component::stats();
    s.press(NamedKey::ArrowDown, Modifiers::default());
    let frame = s.frame("highlight next option")?;
    let after = gui::component::stats();
    s.settle()?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.settle()?;
    assert_eq!(value.get_untracked().as_deref(), Some("Option 1"));
    assert_eq!(after.setups, before.setups);
    assert_eq!(after.unmounts, before.unmounts);
    Ok((
        after.setups.saturating_sub(before.setups),
        after.unmounts.saturating_sub(before.unmounts),
        frame.bindings,
    ))
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score reads the measured work")]
fn combobox_highlight_is_bounded_by_the_visible_options() -> Result<(), ScenarioError> {
    let small = combobox_highlight_counts(50)?;
    let large = combobox_highlight_counts(1_000)?;
    assert_eq!(small, large);
    let (setups, unmounts, bindings) = large;
    assert!(bindings <= 5, "moving the highlight woke {bindings} bindings");
    println!("\nFORM-MEASURE combobox-highlight: setups {setups} unmounts {unmounts} bindings {bindings}");
    Ok(())
}
