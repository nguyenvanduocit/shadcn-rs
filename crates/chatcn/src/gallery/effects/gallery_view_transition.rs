//! Gallery view transition examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Gallery view transition",
        "Open a tiled gallery in a keyboard-operated lightbox.",
        [
            example(
                "Preview",
                gallery_view_transition(GalleryViewTransitionProps::default().items(vec![
                    GalleryEffectItem {
                        id: "terrace".into(),
                        alt: "Window on the terrace".into(),
                        caption: "Afternoon light".into(),
                        image: EffectRaster::grayscale(42, 42, |x, y| 0.35 + 0.60 * x * y),
                        ..Default::default()
                    },
                    GalleryEffectItem {
                        id: "rain".into(),
                        alt: "Rain over the park".into(),
                        image: EffectRaster::grayscale(42, 42, |x, y| (x * 15.0 - y * 4.0).sin() * 0.4 + 0.5),
                        ..Default::default()
                    },
                ])),
            ),
            example(
                "Alternate state",
                gallery_view_transition(
                    GalleryViewTransitionProps::default()
                        .transition(GalleryTransition::Fade)
                        .columns(2)
                        .tile_aspect(0.75)
                        .items(vec![GalleryEffectItem {
                            id: "tall".into(),
                            alt: "Tall study".into(),
                            image: EffectRaster::grayscale(40, 60, |x, y| x * y),
                            ..Default::default()
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "gallery-view-transition-tile")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
