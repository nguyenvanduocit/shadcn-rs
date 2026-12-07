//! Gallery for api-keys.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{ApiKeyRecord, ApiKeysProps, api_keys};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    api_keys(
        ApiKeysProps::default()
            .keys(vec![
                ApiKeyRecord::default()
                    .id("k1".into())
                    .name("Development".into())
                    .last_four("1234".into()),
            ])
            .on_create(|_| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Api-keys", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "api-keys-create")?;
    s.frame("changed")?;
    Ok(())
}
