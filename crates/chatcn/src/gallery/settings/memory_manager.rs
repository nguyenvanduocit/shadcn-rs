//! Gallery for memory-manager.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{Memory, MemoryManagerProps, memory_manager};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    memory_manager(
        MemoryManagerProps::default()
            .memories(vec![
                Memory::default()
                    .id("m1".into())
                    .text("Prefers concise meeting notes.".into()),
            ])
            .on_delete(|_| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Memory-manager", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "memory-manager-delete")?;
    s.frame("changed")?;
    Ok(())
}
