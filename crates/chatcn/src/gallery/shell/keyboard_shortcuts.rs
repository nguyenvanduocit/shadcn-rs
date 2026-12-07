//! Keyboard shortcuts gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{KeyboardShortcutsProps, keyboard_shortcuts};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the keyboard shortcuts example.
pub fn render() -> Element {
    page_frame(
        "Keyboard shortcuts",
        "Filter actions by name or area.",
        [example(
            "Keyboard shortcuts",
            keyboard_shortcuts(KeyboardShortcutsProps::default()),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "keyboard-shortcuts-trigger")?;
    s.frame("shortcuts open")?;
    click_named(s, "keyboard-shortcuts-filter")?;
    s.type_text("sidebar");
    s.frame("sidebar shortcut")?;
    Ok(())
}
