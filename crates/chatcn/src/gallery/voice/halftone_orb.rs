//! Halftone orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{HalftoneOrbProps, VoiceOrbSize, VoiceOrbState, halftone_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Halftone orb",
        "",
        [
            example(
                "Halftone orb",
                halftone_orb(
                    HalftoneOrbProps::default()
                        .state(VoiceOrbState::Listening)
                        .simulate(true),
                ),
            ),
            example(
                "Speaking · reduced motion",
                halftone_orb(
                    HalftoneOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                halftone_orb(
                    HalftoneOrbProps::default()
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
    crate::gallery::click_named(s, "halftone-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
