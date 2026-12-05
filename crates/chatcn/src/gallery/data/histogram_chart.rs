//! Histogram gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{HistogramChartProps, HistogramTarget, histogram_chart};
use crate::gallery::{example, page_frame};

/// Mount the gallery example.
pub fn render() -> Element {
    page_frame(
        "Histogram chart",
        "Explore the response-time distribution by changing the bin width.",
        [example(
            "Checkout latency",
            histogram_chart(
                HistogramChartProps::default()
                    .title("Checkout latency")
                    .unit("ms")
                    .values(
                        (0..120_i32)
                            .map(|i| 180.0 + f64::from(i.saturating_mul(73) % 790))
                            .collect(),
                    )
                    .target(Some(HistogramTarget::new(800.0))),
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
