//! Turn indicator gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{TurnIndicatorProps, TurnSpeaker, TurnTimelineProps, VoiceTurn, turn_indicator, turn_timeline};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Turn indicator",
        "",
        [
            example(
                "Turn indicator",
                turn_indicator(
                    TurnIndicatorProps::default()
                        .speaker(TurnSpeaker::Both)
                        .agent_level(0.6)
                        .user_level(0.8),
                ),
            ),
            example("Thinking", turn_indicator(TurnIndicatorProps::default().thinking(true))),
            example(
                "Timeline",
                turn_timeline(TurnTimelineProps::default().duration(10000).turns(vec![
                    VoiceTurn {
                        id: "u".to_owned(),
                        speaker: TurnSpeaker::User,
                        start: 1000,
                        end: Some(4500),
                    },
                    VoiceTurn {
                        id: "a".to_owned(),
                        speaker: TurnSpeaker::Agent,
                        start: 3000,
                        end: Some(8000),
                    },
                ])),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
