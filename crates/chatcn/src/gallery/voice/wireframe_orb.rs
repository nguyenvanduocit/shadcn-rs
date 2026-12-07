//! Wireframe orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{VoiceOrbSize, VoiceOrbState, WireframeOrbProps, wireframe_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Wireframe orb",
        "",
        [
            example(
                "Wireframe orb",
                wireframe_orb(
                    WireframeOrbProps::default()
                        .state(VoiceOrbState::Listening)
                        .simulate(true),
                ),
            ),
            example(
                "Speaking · reduced motion",
                wireframe_orb(
                    WireframeOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                wireframe_orb(
                    WireframeOrbProps::default()
                        .state(VoiceOrbState::Muted)
                        .size(VoiceOrbSize::Sm),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "wireframe-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
