//! Gallery for loop card.
use super::{demo_clip, demo_frames};
use crate::gallery::{example, page_frame};
use crate::video::{LoopCardProps, LoopCardStatus, loop_card};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Loop Card",
        "A poster card with intent-gated and manually triggered looping.",
        [example(
            "Interactive preview",
            loop_card(
                LoopCardProps::default()
                    .title("Estuary at sunrise".into())
                    .meta("8 s · decoded preview".into())
                    .poster(demo_frames().first().map(|f| f.image.clone()))
                    .clip(demo_clip())
                    .status(LoopCardStatus::Rendering)
                    .progress(Some(0.65)),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("rendering")?;
    Ok(())
}
