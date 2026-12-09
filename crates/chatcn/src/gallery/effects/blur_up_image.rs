//! Blur up image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Blur up image",
        "Reserve the final crop and fade from a decoded miniature.",
        [
            example(
                "Preview",
                blur_up_image(
                    BlurUpImageProps::default()
                        .alt("Low-resolution mountain preview".into())
                        .tone(BlurUpTone::Dithered)
                        .thumb_preview(EffectRaster::grayscale(32, 20, |x, y| {
                            if y > 0.5 + x.sin() * 0.28 { 0.13 } else { 0.76 }
                        })),
                ),
            ),
            example(
                "Alternate state",
                blur_up_image(
                    BlurUpImageProps::default()
                        .alt("Expired link".into())
                        .status(EffectImageStatus::Error)
                        .aspect_ratio(Some(1.0)),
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
