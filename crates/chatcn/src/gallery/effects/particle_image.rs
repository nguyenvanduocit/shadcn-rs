//! Particle image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Particle image",
        "Gather a raster image into individually shaded dots.",
        [
            example(
                "Preview",
                particle_image(
                    ParticleImageProps::default()
                        .alt("A bright ring in particles".into())
                        .image(EffectRaster::grayscale(88, 56, |x, y| {
                            (1.0 - ((x - 0.5).hypot(y - 0.5) - 0.25).abs() * 13.0).max(0.0)
                        }))
                        .columns(58),
                ),
            ),
            example(
                "Alternate state",
                particle_image(
                    ParticleImageProps::default()
                        .alt("Particle image without a source".into())
                        .status(EffectImageStatus::Error),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
