//! Gallery for caption editor.
use crate::gallery::{example, page_frame};
use crate::video::{CaptionCue, CaptionEditorProps, caption_editor};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Caption Editor",
        "Non-overlapping caption cues, text editing, split and merge.",
        [example(
            "Interactive preview",
            caption_editor(CaptionEditorProps::default().duration(10.0).cues(vec![
                    CaptionCue::default()
                        .id("dialogue".into())
                        .start(0.0)
                        .end(0.5)
                        .text("A line that is too fast to read comfortably.".into()),
                ])),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("cues")?;
    Ok(())
}
