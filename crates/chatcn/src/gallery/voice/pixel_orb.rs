//! Pixel orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{PixelOrbProps, VoiceOrbSize, VoiceOrbState, pixel_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Pixel orb",
        "",
        [
            example(
                "Pixel orb",
                pixel_orb(PixelOrbProps::default().state(VoiceOrbState::Listening).simulate(true)),
            ),
            example(
                "Speaking · reduced motion",
                pixel_orb(
                    PixelOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                pixel_orb(
                    PixelOrbProps::default()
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
    crate::gallery::click_named(s, "pixel-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
