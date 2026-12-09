//! Describe image gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{DescribeImageProps, DescribeImageSource, describe_image};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the describe image example.
pub fn render() -> Element {
    page_frame(
        "Describe image",
        "Start with an image and refine the proposed prompt.",
        [example(
            "Describe image",
            describe_image(
                DescribeImageProps::default()
                    .default_image(Some(DescribeImageSource {
                        image: sample().and_then(|r| r.image()),
                        alt: "Desert study".into(),
                        name: "study.png".into(),
                        media_type: "image/png".into(),
                        size: 800,
                    }))
                    .prompts(Some(vec!["Desert clay in the late afternoon".into()]))
                    .on_use(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "describe-image-candidate")?;
    s.frame("interaction")?;
    Ok(())
}
