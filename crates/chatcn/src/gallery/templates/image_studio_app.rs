//! Image Studio App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{ImageStudioAppProps, TemplateLayout, TemplateProject, image_studio_app};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Image Studio App",
        "Generate images, save collections, and keep edit lineage while working on a credit budget.",
        [example(
            "Image Studio App",
            image_studio_app(
                ImageStudioAppProps::default()
                    .projects(vec![
                        TemplateProject::default().id("campaign".into()).name("Campaign".into()),
                    ])
                    .default_prompt("An editorial portrait in blue light".into())
                    .credits(1.0)
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("prompt")?;
    click_named(s, "image-studio-generate")?;
    s.frame("short-balance")?;
    Ok(())
}
