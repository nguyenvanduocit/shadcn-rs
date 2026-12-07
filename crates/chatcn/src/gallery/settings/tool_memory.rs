//! Gallery for tool-memory.
use crate::gallery::{example, page_frame};
use crate::settings::{ToolMemoryProps, tool_memory};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    tool_memory(ToolMemoryProps::default().memory("Prefers a concise summary.".into()))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Tool-memory", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
