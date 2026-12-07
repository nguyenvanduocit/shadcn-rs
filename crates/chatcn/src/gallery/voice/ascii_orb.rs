//! ASCII orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{AsciiOrbProps, VoiceOrbSize, VoiceOrbState, ascii_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "ASCII orb",
        "",
        [
            example(
                "ASCII orb",
                ascii_orb(AsciiOrbProps::default().state(VoiceOrbState::Listening).simulate(true)),
            ),
            example(
                "Speaking · reduced motion",
                ascii_orb(
                    AsciiOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                ascii_orb(
                    AsciiOrbProps::default()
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
    crate::gallery::click_named(s, "ascii-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
