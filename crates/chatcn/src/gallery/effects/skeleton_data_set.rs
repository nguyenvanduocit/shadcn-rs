//! Skeleton data set examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Skeleton data set",
        "Reserve code, table, chart and map geometry while data loads.",
        [
            example(
                "Preview",
                skeleton_data_set(
                    SkeletonDataSetProps::default()
                        .delay_ms(0)
                        .kind(SkeletonKind::Table(SkeletonTableSpec::default()))
                        .label("Loading table".into()),
                ),
            ),
            example(
                "Alternate state",
                skeleton_data_set(
                    SkeletonDataSetProps::default()
                        .delay_ms(0)
                        .pulse(false)
                        .kind(SkeletonKind::Chart {
                            line: true,
                            points: 12,
                            grid_lines: 4,
                            height: 150.0,
                        }),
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
