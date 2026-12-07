//! Gallery for memory-chip.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{MemoryChipEntry, MemoryChipProps, memory_chip};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    memory_chip(
        MemoryChipProps::default()
            .memories(vec![
                MemoryChipEntry::default()
                    .id("editor".into())
                    .text("Prefers Vim key bindings.".into()),
            ])
            .on_undo(|| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Memory-chip", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "memory-chip-view")?;
    s.frame("changed")?;
    Ok(())
}
