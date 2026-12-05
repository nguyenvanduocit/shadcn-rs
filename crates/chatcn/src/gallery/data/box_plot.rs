//! Box plot gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{BoxPlotGroup, BoxPlotProps, BoxPlotReference, box_plot};
use crate::gallery::{example, page_frame};

/// Mount the gallery example.
pub fn render() -> Element {
    page_frame(
        "Box plot",
        "Compare typical and unusual resolution times across queues.",
        [example(
            "Resolution by queue",
            box_plot(
                BoxPlotProps::default()
                    .title("Ticket resolution")
                    .unit("h")
                    .groups(vec![
                        BoxPlotGroup::new("Billing", vec![1.0, 2.0, 3.0, 4.0, 5.0, 14.0]),
                        BoxPlotGroup::new("Technical", vec![2.0, 4.0, 5.0, 8.0, 10.0, 12.0]),
                    ])
                    .reference(Some(BoxPlotReference::new(8.0, Some("Target".into())))),
            ),
        )],
    )
    .into_element()
}

/// Capture the example after the layout settles.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    Ok(())
}
