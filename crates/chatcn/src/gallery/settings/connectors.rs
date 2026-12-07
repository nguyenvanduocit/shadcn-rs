//! Gallery for connectors.
use crate::gallery::{example, page_frame};
use crate::settings::{Connector, ConnectorStatus, ConnectorsProps, connectors};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    connectors(ConnectorsProps::default().connectors(vec![
            Connector::default()
                .id("files".into())
                .name("Project files".into())
                .status(ConnectorStatus::Connected)
                .account(Some("Workspace account".into())),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Connectors", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
