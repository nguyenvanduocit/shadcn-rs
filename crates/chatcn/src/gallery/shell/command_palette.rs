//! Command palette gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{CommandPaletteItem, CommandPaletteProps, command_palette};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the command palette example.
pub fn render() -> Element {
    page_frame(
        "Command palette",
        "Find commands by name or keyword.",
        [example(
            "Command palette",
            command_palette(CommandPaletteProps::default().items(vec![CommandPaletteItem {
                id: "new".into(),
                label: "New conversation".into(),
                ..Default::default()
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "command-palette-trigger")?;
    click_named(s, "command-palette-query")?;
    s.type_text("new");
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.frame("matching command")?;
    Ok(())
}
