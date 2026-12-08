//! Score card gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Score card",
            "Read the live score and inspect a key moment.",
            [
                example(
                    "Interactive widget",
                    score_card(
                        ScoreCardProps::default()
                            .competition("Coastal league".to_owned())
                            .home(ScoreTeam {
                                name: "Harbour".to_owned(),
                                score: Some(1),
                                ..Default::default()
                            })
                            .away(ScoreTeam {
                                name: "Bay".to_owned(),
                                score: Some(0),
                                ..Default::default()
                            })
                            .minute(61)
                            .events(vec![ScoreEvent {
                                id: "goal".to_owned(),
                                minute: 58,
                                added: 0,
                                home: true,
                                kind: ScoreEventKind::Goal,
                                player: "R. Hall".to_owned(),
                                detail: "Header from a corner".to_owned(),
                            }]),
                    ),
                ),
                example(
                    "Alternate state",
                    score_card(
                        ScoreCardProps::default()
                            .phase(ScorePhase::Scheduled)
                            .kickoff("Saturday at 14:00".to_owned()),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "score-event-mark")?;
    s.frame("changed")?;

    Ok(())
}
