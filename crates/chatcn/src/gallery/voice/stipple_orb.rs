//! Stipple orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{StippleOrbProps, VoiceOrbSize, VoiceOrbState, stipple_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Stipple orb",
        "",
        [
            example(
                "Stipple orb",
                stipple_orb(
                    StippleOrbProps::default()
                        .state(VoiceOrbState::Listening)
                        .simulate(true),
                ),
            ),
            example(
                "Speaking · reduced motion",
                stipple_orb(
                    StippleOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                stipple_orb(
                    StippleOrbProps::default()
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
    crate::gallery::click_named(s, "stipple-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
