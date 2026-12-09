//! Video Studio App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{TemplateLayout, VideoStudioAppProps, VsProject, video_studio_app};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Video Studio App",
        "Generate takes, review them in sync, and place finished shots into a project edit.",
        [example(
            "Video Studio App",
            video_studio_app(
                VideoStudioAppProps::default()
                    .projects(vec![
                        VsProject::default()
                            .id("coast".into())
                            .name("Coastal film".into())
                            .shots(vec![
                                crate::video::StoryboardShot::default()
                                    .id("opening".into())
                                    .prompt("A push toward the cape".into()),
                            ]),
                    ])
                    .default_prompt("Waves meet the cliffs".into())
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("generate")?;
    click_named(s, "video-studio-storyboard")?;
    s.frame("storyboard")?;
    Ok(())
}
