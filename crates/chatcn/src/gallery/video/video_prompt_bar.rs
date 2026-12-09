//! Gallery for video prompt bar.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{VideoPromptBarProps, video_prompt_bar};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Video Prompt Bar",
        "Compose a video request with camera, reference frames and a live credit budget.",
        [example(
            "Interactive preview",
            video_prompt_bar(
                VideoPromptBarProps::default()
                    .default_value("A tracking shot across the harbor".into())
                    .balance(Some(3.0))
                    .on_generate(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("budget")?;
    click_named(s, "video-prompt-bar-prompt")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.frame("blocked")?;
    Ok(())
}
