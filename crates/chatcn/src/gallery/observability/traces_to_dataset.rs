//! Map corrected replies to expected outputs.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{DatasetMapping, DatasetTrace, TracesToDatasetProps, traces_to_dataset};

/// Mount a mapping with one incomplete trace.
pub fn render() -> Element {
    let traces = vec![
        DatasetTrace {
            id: "A-91".to_owned(),
            fields: serde_json::json!({"question": "Where is my order?", "correction": "Ask for the order number."}),
            meta: Some("Reviewed".to_owned()),
        },
        DatasetTrace {
            id: "A-92".to_owned(),
            fields: serde_json::json!({"question": "Can I return it?"}),
            meta: Some("Awaiting review".to_owned()),
        },
    ];
    page_frame(
        "Traces to dataset",
        "Choose evaluation examples and preview how fields will be saved.",
        [example(
            "Review examples",
            traces_to_dataset(
                TracesToDatasetProps::default()
                    .traces(traces)
                    .datasets(vec!["Support answers".to_owned()])
                    .default_mapping(DatasetMapping {
                        input: Some("question".to_owned()),
                        expected: Some("correction".to_owned()),
                    })
                    .on_add(|request| request.finish(Ok(()))),
            ),
        )],
    )
    .into_element()
}

/// Preview and submit the mapped cases.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "traces-to-dataset-all")?;
    s.frame("mapping preview")?;
    click_named(s, "traces-to-dataset-add")?;
    s.frame("cases added")?;
    Ok(())
}
