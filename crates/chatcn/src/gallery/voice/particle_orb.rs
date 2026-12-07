//! Particle orb gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{ParticleOrbProps, VoiceOrbSize, VoiceOrbState, particle_orb};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Particle orb",
        "",
        [
            example(
                "Particle orb",
                particle_orb(
                    ParticleOrbProps::default()
                        .state(VoiceOrbState::Listening)
                        .simulate(true),
                ),
            ),
            example(
                "Speaking · reduced motion",
                particle_orb(
                    ParticleOrbProps::default()
                        .state(VoiceOrbState::Speaking)
                        .reduced_motion(Some(true))
                        .size(VoiceOrbSize::Md),
                ),
            ),
            example(
                "Muted",
                particle_orb(
                    ParticleOrbProps::default()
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
    crate::gallery::click_named(s, "particle-orb-pause")?;
    s.frame("paused")?;
    Ok(())
}
