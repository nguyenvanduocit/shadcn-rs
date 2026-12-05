//! Playback of an order lookup.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{RunReplayProps, run_replay};

/// Mount a recorded run with playback controls.
pub fn render() -> Element {
    page_frame(
        "Run replay",
        "Revisit a recorded run step by step.",
        [example(
            "Order lookup",
            run_replay(
                RunReplayProps::default()
                    .steps(super::run_scrubber::steps())
                    .meta("Run 104".to_owned()),
            ),
        )],
    )
    .into_element()
}

/// Start the replay, advance the clock and pause.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "run-replay-toggle")?;
    s.wait(std::time::Duration::from_millis(350));
    click_named(s, "run-replay-toggle")?;
    s.frame("paused")?;
    Ok(())
}
