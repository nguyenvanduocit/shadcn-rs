//! Work performed by the mounted dropdown at each keyboard interaction.

use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, div};
use shadcn::dropdown_menu::{
    MenuItem, dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_sub, dropdown_menu_sub_content,
    dropdown_menu_sub_trigger, dropdown_menu_trigger,
};

fn page() -> gui::Element {
    let sub = dropdown_menu_sub()
        .child(dropdown_menu_sub_trigger("More", MenuItem::default()))
        .child(dropdown_menu_sub_content().child(dropdown_menu_item("Child", MenuItem::default()).child("Child")));
    dropdown_menu()
        .child(dropdown_menu_trigger(div().width(120.0).height(30.0).child("Open")))
        .child(
            dropdown_menu_content()
                .child(sub)
                .child(dropdown_menu_item("Last", MenuItem::default()).child("Last")),
        )
        .into_element()
}

#[test]
fn a_scheme_switch_and_submenu_keep_the_parent_rows_mounted() -> Result<(), gui::ScenarioError> {
    let theme = shadcn::use_theme();
    let mut s = Scenario::measuring(page, 640, 400, 1.0)?;
    s.settle()?;
    s.click_text("Open")?;
    s.settle()?;
    let parent = |s: &Scenario| {
        let node = |name| {
            s.last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .expect("mounted menu part")
        };
        let panel = node("dropdown-menu-content");
        (panel.id, node("dropdown-menu-sub-trigger").id, panel.look.background)
    };
    let (panel, trigger, light) = parent(&s);
    let before = gui::component::stats();
    s.act("switch scheme", || theme.update(|t| t.scheme = t.scheme.toggled()));
    s.settle()?;
    let (next_panel, next_trigger, dark) = parent(&s);
    assert_ne!(light, dark);
    assert_eq!(dark, Some(theme.color(shadcn::theme::ColorRole::Popover)));
    assert_eq!((panel, trigger), (next_panel, next_trigger));
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle()?;
    s.press(NamedKey::ArrowRight, Modifiers::default());
    s.settle()?;
    s.locate("Child")?;
    assert_eq!(parent(&s), (panel, trigger, dark));
    let after = gui::component::stats();
    assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score reads the measured work")]
fn menu_interactions() -> Result<(), gui::ScenarioError> {
    let mut s = Scenario::measuring(page, 640, 400, 1.0)?;
    s.settle()?;
    let (x, y) = s.locate("Open")?;
    for label in ["open", "highlight", "submenu"] {
        let before = gui::component::stats();
        match label {
            "open" => {
                s.click(x, y);
            }
            "highlight" => s.press(NamedKey::ArrowDown, Modifiers::default()),
            _ => s.press(NamedKey::ArrowRight, Modifiers::default()),
        }
        let frame = s.frame(label)?;
        let after = gui::component::stats();
        let setups = after.setups.abs_diff(before.setups);
        let unmounts = after.unmounts.abs_diff(before.unmounts);
        let bindings = frame.bindings;
        println!("MENU-MEASURE {label}: setups {setups} unmounts {unmounts} bindings {bindings}");
        s.locate(if label == "submenu" { "Child" } else { "More" })?;
    }
    Ok(())
}
