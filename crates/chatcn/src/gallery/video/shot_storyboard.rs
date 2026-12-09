//! Gallery for shot storyboard.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{ShotStoryboardProps, StoryboardShot, shot_storyboard};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Shot Storyboard",
        "An editable storyboard with shot-scoped generation and reorder.",
        [example(
            "Interactive preview",
            shot_storyboard(
                ShotStoryboardProps::default()
                    .default_shots(vec![
                        StoryboardShot::default()
                            .id("opening".into())
                            .prompt("Fog on the estuary".into()),
                    ])
                    .balance(Some(20.0)),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("draft")?;
    click_named(s, "shot-storyboard-add")?;
    s.frame("added")?;
    Ok(())
}
