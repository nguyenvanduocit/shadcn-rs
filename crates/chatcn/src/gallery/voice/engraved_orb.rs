//! Engraved orb preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{EngravedOrbProps, VoiceOrbState, engraved_orb};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Engraved orb",
            "",
            [example(
                "Preview",
                engraved_orb(
                    EngravedOrbProps::default()
                        .state(VoiceOrbState::Thinking)
                        .lines(Some(25)),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "engraved-orb-pause")?;
    s.frame("changed")?;
    Ok(())
}
