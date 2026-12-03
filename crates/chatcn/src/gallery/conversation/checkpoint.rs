//! Checkpoint: a marker in the thread to rewind to, which asks first and says what the rewind removes.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::conversation::{CheckpointFile, CheckpointProps, checkpoint};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let marks = stack(16.0)
            .width(620.0)
            .child(checkpoint(
                CheckpointProps::default()
                    .time("15:42".to_owned())
                    .messages(4_usize)
                    .files(vec![
                        CheckpointFile::new("src/app/settings/page.tsx")
                            .additions(Some(18))
                            .deletions(Some(64)),
                        CheckpointFile::new("src/lib/schedule.ts").additions(Some(3)),
                    ]),
            ))
            .child(checkpoint(
                CheckpointProps::default().time("15:58".to_owned()).restoring(true),
            ))
            .child(checkpoint(
                CheckpointProps::default().time("16:10".to_owned()).disabled(true),
            ));
        page_frame(
            "Checkpoint",
            "A point to rewind the conversation and its file changes to; it asks first and says what is lost.",
            [example("Checkpoints", marks)],
        )
    })
    .into_element()
}

/// The markers, then the confirmation.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("checkpoints")?;
    crate::gallery::click_named(s, "checkpoint-rewind")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("asks first")?;
    Ok(())
}
