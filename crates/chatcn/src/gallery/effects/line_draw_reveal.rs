//! Line draw reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Line draw reveal",
        "Reveal paths at a constant pen speed.",
        [
            example(
                "Preview",
                line_draw_reveal(
                    LineDrawRevealProps::default()
                        .label("Upload pipeline".into())
                        .progress(Some(0.68))
                        .strokes(vec![DrawStroke {
                            points: vec![
                                (0.1, 0.3),
                                (0.35, 0.3),
                                (0.35, 0.7),
                                (0.55, 0.7),
                                (0.75, 0.4),
                                (0.92, 0.4),
                            ],
                            ..Default::default()
                        }]),
                ),
            ),
            example(
                "Alternate state",
                line_draw_reveal(
                    LineDrawRevealProps::default()
                        .label("Held before drawing".into())
                        .play(false),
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
