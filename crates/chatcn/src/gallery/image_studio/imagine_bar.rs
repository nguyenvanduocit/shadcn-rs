//! Imagine bar gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ImagineBarProps, StudioImageModel, imagine_bar};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the imagine bar example.
pub fn render() -> Element {
    page_frame(
        "Imagine bar",
        "Build a request with a model and image count.",
        [example(
            "Imagine bar",
            imagine_bar(
                ImagineBarProps::default()
                    .models(vec![StudioImageModel {
                        id: "studio".into(),
                        name: "Studio".into(),
                        credits: 2,
                        ..Default::default()
                    }])
                    .default_value("Dunes at blue hour".into())
                    .on_generate(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "imagine-bar-generate")?;
    s.frame("interaction")?;
    Ok(())
}
