use std::sync::Arc;

use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, ScenarioError, Signal};
use shadcn::{CommandItem, CommandSection, combobox_input, combobox_items, combobox_list};

fn editor<M: shadcn::select::SelectModel>(values: Signal<M>) -> Result<Scenario, ScenarioError> {
    Scenario::measuring(
        move || {
            let options = Arc::new(vec![CommandSection::group(
                None,
                ["Alpha", "Beta", "Next.js"].map(CommandItem::new),
            )]);
            combobox_input(combobox_list(
                "Filter",
                combobox_items(options, |item, row, indicator| {
                    row.child(item.value.clone()).child(indicator)
                }),
            ))
            .model(values)
            .into_element()
        },
        320,
        160,
        1.0,
    )
}

fn editor_node(scene: &Scenario) -> Result<&gui::layout::FrameNode, ScenarioError> {
    scene
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("combobox-editor"))
        .ok_or_else(|| ScenarioError::TextNotFound("combobox-editor".into()))
}

fn click_editor(scene: &mut Scenario) -> Result<(), ScenarioError> {
    let bounds = editor_node(scene)?.bounds(gui::inspect::OUTSIDE);
    scene.click(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    scene.settle()
}

#[test]
fn clearing_the_selected_text_clears_the_model_even_after_dismissal() -> Result<(), ScenarioError> {
    let value = Signal::new(None::<String>);
    let mut scene = editor(value)?;
    scene.settle()?;
    click_editor(&mut scene)?;
    scene.type_text("Next");
    scene.settle()?;
    scene.press(NamedKey::Enter, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| value.get()).as_deref(), Some("Next.js"));
    scene.shortcut(
        'a',
        Modifiers::default()
            .command(cfg!(target_os = "macos"))
            .control(!cfg!(target_os = "macos")),
    );
    scene.press(NamedKey::Backspace, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| value.get()), None);
    scene.press(NamedKey::Escape, Modifiers::default());
    scene.settle()?;
    assert!(scene.last().nodes.iter().all(|n| n.name != Some("combobox-viewport")));
    assert!(matches!(&editor_node(&scene)?.content, gui::layout::Content::Input { edit, .. } if edit.text.is_empty()));
    Ok(())
}

#[test]
fn selected_chips_change_the_inline_editors_inset() -> Result<(), ScenarioError> {
    let values = Signal::new(Vec::<String>::new());
    let mut scene = editor(values)?;
    let right = |scene: &Scenario| -> Result<f32, ScenarioError> {
        let bounds = editor_node(scene)?.bounds(gui::inspect::OUTSIDE);
        Ok(bounds.x + bounds.width)
    };
    scene.settle()?;
    let empty = right(&scene)?;
    scene.act("select Alpha", || values.set(vec![String::from("Alpha")]));
    scene.settle()?;
    let design = shadcn::design::VEGA;
    assert_eq!(
        right(&scene)? - empty,
        design.field.padding[0] - design.parts.combobox.chips_inset
    );
    scene.act("clear chips", || values.set(Vec::new()));
    scene.settle()?;
    assert_eq!(right(&scene)?, empty);
    Ok(())
}

#[test]
fn backspace_in_an_empty_editor_removes_only_the_last_chip() -> Result<(), ScenarioError> {
    let values = Signal::new(vec![String::from("Alpha"), String::from("Beta")]);
    let mut scene = editor(values)?;
    scene.settle()?;
    click_editor(&mut scene)?;
    assert!(scene.last().nodes.iter().any(|n| n.name == Some("combobox-viewport")));
    scene.type_text("B");
    scene.settle()?;
    scene.press(NamedKey::Backspace, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| values.get()), ["Alpha", "Beta"]);
    scene.press(NamedKey::Backspace, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| values.get()), ["Alpha"]);
    Ok(())
}

#[test]
fn removing_a_chip_updates_the_model_and_returns_focus_to_the_editor() -> Result<(), ScenarioError> {
    let values = Signal::new(vec![String::from("Alpha"), String::from("Beta")]);
    let mut scene = editor(values)?;
    scene.settle()?;
    let remove = scene
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("combobox-chip-remove"))
        .ok_or_else(|| ScenarioError::TextNotFound("chip remove".into()))?
        .bounds(gui::inspect::OUTSIDE);
    scene.click(remove.x + remove.width / 2.0, remove.y + remove.height / 2.0);
    scene.settle()?;
    assert_eq!(scene.read(|| values.get()), ["Beta"]);
    scene.press(NamedKey::ArrowDown, Modifiers::default());
    scene.settle()?;
    scene.type_text("Al");
    scene.settle()?;
    scene.press(NamedKey::Enter, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| values.get()), ["Beta", "Alpha"]);
    Ok(())
}
