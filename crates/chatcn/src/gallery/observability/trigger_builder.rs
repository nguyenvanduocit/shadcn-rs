//! A rule that directs incoming receipts to a classifier.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{
    TriggerAgent, TriggerBuilderProps, TriggerEventType, TriggerField, TriggerFilter, TriggerRule, trigger_builder,
};

/// Mount the working rule and an invalid test event.
pub fn render() -> Element {
    let props = TriggerBuilderProps::default()
        .events(vec![TriggerEventType {
            id: "receipt".to_owned(),
            label: "Receipt received".to_owned(),
            fields: vec![TriggerField {
                path: "tags".to_owned(),
                label: "Tags".to_owned(),
            }],
            sample: serde_json::json!({"id": 104, "tags": ["travel", "expense"]}),
            ..TriggerEventType::default()
        }])
        .agents(vec![TriggerAgent {
            id: "classifier".to_owned(),
            name: "Receipt classifier".to_owned(),
            detail: None,
        }]);
    let rule = TriggerRule {
        event_id: "receipt".to_owned(),
        agent_id: "classifier".to_owned(),
        input: "Classify receipt {{id}}.".to_owned(),
        filters: vec![TriggerFilter {
            path: "tags".to_owned(),
            value: "travel".to_owned(),
            ..TriggerFilter::default()
        }],
    };
    page_frame(
        "Trigger builder",
        "Try an event against an agent rule before enabling it.",
        [
            example(
                "Receipt routing",
                trigger_builder(props.clone()).default_value(rule.clone()),
            ),
            example(
                "Invalid test data",
                trigger_builder(props.read_only(true))
                    .default_value(rule)
                    .default_test_payload(Some("{".to_owned())),
            ),
        ],
    )
    .into_element()
}

/// Add a predicate to the editable rule.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "trigger-builder-add-filter")?;
    s.frame("new filter")?;
    Ok(())
}
