//! Gallery for key-reveal-once.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{KeyRevealOnceProps, key_reveal_once};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    key_reveal_once(
        KeyRevealOnceProps::default()
            .name("Local development".into())
            .secret("example-only".into())
            .env_name(Some("DEMO_KEY".into())),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Key-reveal-once", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "key-reveal-once-done")?;
    s.frame("changed")?;
    Ok(())
}
