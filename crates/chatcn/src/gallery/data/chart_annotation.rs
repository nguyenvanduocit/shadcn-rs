//! Chart annotation gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{AnnotatedChartProps, AnnotationKind, AnnotationPoint, ChartAnnotation, annotated_chart};
use crate::gallery::{click_named, example, page_frame};

/// Mount the gallery example.
pub fn render() -> Element {
    page_frame(
        "Chart annotation",
        "Follow the events behind a change in the data.",
        [example(
            "Checkout errors",
            annotated_chart(
                AnnotatedChartProps::default()
                    .title("Checkout errors")
                    .data(vec![
                        AnnotationPoint::new("Mon", 12.0),
                        AnnotationPoint::new("Tue", 57.0),
                        AnnotationPoint::new("Wed", 29.0),
                        AnnotationPoint::new("Thu", 15.0),
                    ])
                    .annotations(vec![
                        ChartAnnotation::new("spike", "Tue", AnnotationKind::Anomaly, "Error spike"),
                        ChartAnnotation::new("rollback", "Wed", AnnotationKind::Event, "Rollback"),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the example after the layout settles.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "chart-annotation-callout")?;
    s.settle()?;
    s.frame("selected")?;
    Ok(())
}
