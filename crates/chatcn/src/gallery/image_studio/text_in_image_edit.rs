//! Text in image edit gallery.

use super::b38_samples::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ImageTextBounds, ImageTextRegion, TextInImageEditProps, text_in_image_edit};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the text in image edit example.
pub fn render() -> Element {
    page_frame(
        "Text in image edit",
        "Edit detected lettering in a source image.",
        [example(
            "Text in image edit",
            text_in_image_edit(
                TextInImageEditProps::default()
                    .src(sample())
                    .regions(vec![ImageTextRegion {
                        id: "title".into(),
                        text: "Desert notes".into(),
                        bounds: ImageTextBounds {
                            x: 0.2,
                            y: 0.3,
                            width: 0.5,
                            height: 0.15,
                        },
                        ..Default::default()
                    }])
                    .on_edit(|request| request.answer.finish(Ok(None))),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "text-in-image-edit-line")?;
    s.frame("interaction")?;
    Ok(())
}
