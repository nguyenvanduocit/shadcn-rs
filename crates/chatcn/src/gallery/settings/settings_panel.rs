//! Gallery for settings-panel.
use crate::gallery::{example, page_frame};
use crate::settings::{SettingsGroup, SettingsPane, SettingsPanelProps, SettingsRow, settings_panel};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    settings_panel(SettingsPanelProps::default().sections(vec![
            SettingsPane::default()
                .value("general".into())
                .title("General".into())
                .groups(vec![SettingsGroup::default().title("Chat".into()).rows(
                    vec![SettingsRow::default().label("Send with Enter".into()).checked(Some(true))],
                )]),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Settings-panel", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
