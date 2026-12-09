//! Batch progress grid examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Batch progress grid",
        "Show a windowed batch of queued, running, and finished tiles.",
        [
            example(
                "Preview",
                batch_progress_grid(
                    BatchProgressGridProps::default()
                        .title("Four variations".into())
                        .items(vec![
                            BatchTile {
                                id: "a".into(),
                                status: BatchTileStatus::Running,
                                progress: Some(0.58),
                                ..Default::default()
                            },
                            BatchTile {
                                id: "b".into(),
                                status: BatchTileStatus::Queued,
                                ..Default::default()
                            },
                            BatchTile {
                                id: "c".into(),
                                status: BatchTileStatus::Failed,
                                reason: "Out of credits".into(),
                                ..Default::default()
                            },
                            BatchTile {
                                id: "d".into(),
                                status: BatchTileStatus::Done,
                                alt: "A completed landscape".into(),
                                image: EffectRaster::grayscale(48, 36, |x, y| x * y),
                                ..Default::default()
                            },
                        ])
                        .on_retry(|_| {}),
                ),
            ),
            example(
                "Alternate state",
                batch_progress_grid(
                    BatchProgressGridProps::default()
                        .columns(Some(2))
                        .items(vec![BatchTile {
                            id: "filtered".into(),
                            status: BatchTileStatus::Filtered,
                            reason: "Provider did not return this result".into(),
                            ..Default::default()
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
