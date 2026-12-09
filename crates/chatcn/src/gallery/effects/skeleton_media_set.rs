//! Skeleton media set examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Skeleton media set",
        "Reserve stable media geometry until decoded content arrives.",
        [
            example(
                "Preview",
                skeleton_media_set(
                    SkeletonMediaSetProps::default()
                        .kind(MediaSkeletonKind::Video)
                        .delay_ms(0)
                        .label(Some("Loading the opening clip".into())),
                ),
            ),
            example(
                "Alternate state",
                skeleton_media_set(
                    SkeletonMediaSetProps::default()
                        .kind(MediaSkeletonKind::Audio)
                        .delay_ms(0)
                        .pulse(false),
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
