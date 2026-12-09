//! Gallery for shot sequencer.
use super::demo_clip;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{SequenceShot, SequenceTransition, ShotSequencerProps, shot_sequencer};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Shot Sequencer",
        "Assemble takes into an ordered sequence and preview transitions at a common clock.",
        [example(
            "Interactive preview",
            shot_sequencer(ShotSequencerProps::default().default_shots(vec![
                    SequenceShot::default()
                        .id("opening".into())
                        .label("Opening".into())
                        .source(demo_clip())
                        .duration(5.0)
                        .transition(SequenceTransition::Dissolve),
                    SequenceShot::default()
                        .id("closing".into())
                        .label("Closing".into())
                        .source(demo_clip())
                        .duration(8.0),
                ])),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("sequence")?;
    click_named(s, "shot-sequencer-shot")?;
    s.frame("jump")?;
    Ok(())
}
