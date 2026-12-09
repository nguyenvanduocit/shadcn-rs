//! Image compare examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::media::{CompareImage, ImageCompareOrientation, ImageCompareProps, MediaRatio, image_compare};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let before = CompareImage {
            src: super::scene(0),
            alt: "Original dusk color grade".to_owned(),
        };
        let after = CompareImage {
            src: super::scene(2),
            alt: "Warm dusk color grade".to_owned(),
        };
        page_frame(
            "Image compare",
            "Drag to compare two color grades at the same scale.",
            [
                example(
                    "Horizontal",
                    image_compare(
                        ImageCompareProps::default()
                            .before(before.clone())
                            .after(after.clone())
                            .aspect_ratio(MediaRatio::Size(16, 9)),
                    ),
                ),
                example(
                    "Vertical",
                    image_compare(
                        ImageCompareProps::default()
                            .before(before.clone())
                            .after(after.clone())
                            .orientation(ImageCompareOrientation::Vertical)
                            .aspect_ratio(MediaRatio::Size(16, 9)),
                    ),
                ),
                example(
                    "Read-only",
                    image_compare(
                        ImageCompareProps::default()
                            .before(before)
                            .after(after)
                            .default_position(34.0)
                            .disabled(true)
                            .aspect_ratio(MediaRatio::Size(16, 9)),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "image-compare-grip")?;
    s.drag((x, y), (x + 65.0, y));
    s.frame("dragged")?;
    Ok(())
}
