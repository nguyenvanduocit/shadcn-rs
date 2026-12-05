//! Chart spec editor gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{ChartSpec, ChartSpecEditorProps, ChartSpecField, ChartSpecFieldKind, chart_spec_editor};
use crate::gallery::{click_named, example, page_frame};

/// Show a chart whose bindings can be edited.
pub fn render() -> Element {
    page_frame(
        "Chart spec editor",
        "Change the chart type, encodings, and grouping.",
        [example(
            "Weekly deliveries",
            chart_spec_editor(
                ChartSpecEditorProps::default()
                    .fields(vec![
                        ChartSpecField::new("week", ChartSpecFieldKind::Temporal),
                        ChartSpecField::new("deliveries", ChartSpecFieldKind::Quantitative),
                    ])
                    .data(vec![
                        serde_json::json!({"week":"Week 1","deliveries":46}),
                        serde_json::json!({"week":"Week 2","deliveries":83}),
                        serde_json::json!({"week":"Week 3","deliveries":71}),
                    ]),
            )
            .default_spec(ChartSpec::new("week", "deliveries"))
            .on_ask(|request| {
                let next = request.current.clone().kind(crate::generative_ui::ChartType::Line);
                request.finish(Ok(next));
            }),
        )],
    )
    .into_element()
}

/// Switch from bars to a line using the type control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "chart-spec-editor-control")?;
    s.frame("line")?;
    Ok(())
}
