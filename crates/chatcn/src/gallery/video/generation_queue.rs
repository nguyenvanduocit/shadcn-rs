//! Gallery for generation queue.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{GenerationQueueProps, QueueJob, QueueJobStatus, generation_queue};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Generation Queue",
        "Windowed generation jobs with accessible reorder, progress and decisions.",
        [example(
            "Interactive preview",
            generation_queue(GenerationQueueProps::default().jobs(vec![
                    QueueJob::default()
                        .id("active".into())
                        .prompt("Clouds over the harbor".into())
                        .status(QueueJobStatus::Rendering)
                        .progress(Some(0.42))
                        .credits(12.0),
                    QueueJob::default()
                        .id("next".into())
                        .prompt("A slow push toward the pier".into()),
                    QueueJob::default()
                        .id("failed".into())
                        .prompt("Blue hour".into())
                        .status(QueueJobStatus::Failed)
                        .error(Some("Source frame expired".into())),
                ])),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("queue")?;
    click_named(s, "generation-queue-notify")?;
    s.frame("notify")?;
    Ok(())
}
