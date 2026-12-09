//! Watch frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Wrist reminder",
                    watch_frame(WatchFrameProps::default(), text("Walk at 5:30")),
                ),
                example(
                    "Round face",
                    watch_frame(
                        WatchFrameProps::default().face(WatchFace::Round).band(false),
                        text("Ready"),
                    ),
                ),
            ]
        };
        page_frame("Watch frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("watches")?;
    Ok(())
}
