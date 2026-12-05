//! Seek through a recorded run.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{RunScrubberProps, RunStep, RunStepKind, RunStepStatus, keyframes_from_steps, run_scrubber};

pub(super) fn steps() -> Vec<RunStep> {
    vec![
        RunStep::new("start", RunStepKind::Input, "Find order 104", 0.0, 300.0),
        RunStep::new("search", RunStepKind::Tool, "Search orders", 500.0, 900.0)
            .output(Some("Found one matching order".to_owned())),
        RunStep::new(
            "review",
            RunStepKind::Approval,
            "Confirm delivery address",
            1_550.0,
            650.0,
        )
        .detail(Some("Pat approved".to_owned())),
        RunStep::new("retry", RunStepKind::Tool, "Fetch tracking", 2_250.0, 700.0).status(RunStepStatus::Error),
    ]
}

/// Mount the timeline with tool, approval, and error markers.
pub fn render() -> Element {
    let steps = steps();
    let keys = keyframes_from_steps(&steps);
    page_frame(
        "Run scrubber",
        "Move the playhead to inspect important steps.",
        [example(
            "Order lookup",
            run_scrubber(
                RunScrubberProps::default()
                    .duration_ms(3_000.0)
                    .steps(steps)
                    .keyframes(keys),
            )
            .default_value(500.0),
        )],
    )
    .into_element()
}

/// Seek to the final frame with the keyboard.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "run-scrubber-slider")?;
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.frame("end")?;
    Ok(())
}
