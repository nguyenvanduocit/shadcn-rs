//! Gallery for agent-permissions-matrix.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{AgentPermissionsMatrixProps, MatrixColumn, MatrixTool, agent_permissions_matrix};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    agent_permissions_matrix(
        AgentPermissionsMatrixProps::default()
            .tools(vec![MatrixTool::default().id("read".into()).name("Read files".into())])
            .columns(vec![
                MatrixColumn::default().id("agent".into()).label("Researcher".into()),
            ])
            .on_save(|_| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Agent-permissions-matrix", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-permissions-matrix-cell")?;
    s.frame("changed")?;
    Ok(())
}
