//! Variant crossfade examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Variant crossfade",
        "Compare decoded variants in a stable image frame.",
        [
            example(
                "Preview",
                variant_crossfade(VariantCrossfadeProps::default().variants(vec![
                    ImageVariant {
                        id: "a".into(),
                        alt: "First landscape".into(),
                        label: Some("Take A".into()),
                        image: EffectRaster::grayscale(48, 48, |x, y| 0.3 + 0.5 * (x * y)),
                        ..Default::default()
                    },
                    ImageVariant {
                        id: "b".into(),
                        alt: "Second landscape".into(),
                        label: Some("Take B".into()),
                        image: EffectRaster::grayscale(48, 48, |x, y| 0.5 + 0.4 * (x * 21.0 - y * 3.0).sin()),
                        ..Default::default()
                    },
                ])),
            ),
            example(
                "Alternate state",
                variant_crossfade(VariantCrossfadeProps::default().show_thumbnails(false).variants(vec![
                    ImageVariant {
                        id: "failed".into(),
                        alt: "Missing variant".into(),
                        status: EffectImageStatus::Error,
                        ..Default::default()
                    },
                ])),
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
