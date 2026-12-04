//! Generative UI renderer: an answer's spec drawn as widgets, a spec still streaming, and A2UI input.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{GenUiProps, gen_ui};

/// A fare chart, a stat and a confirmation in one stack.
pub const ANSWER: &str = r#"{
  "type": "stack", "gap": 12, "children": [
    { "type": "text", "props": { "text": "Fares to Lisbon this month", "variant": "title" } },
    { "type": "chart", "id": "fares", "props": {
      "type": "bar", "title": "Lowest fare by week", "format": "currency", "currency": "USD",
      "data": [
        { "label": "May 4", "value": 412 }, { "label": "May 11", "value": 388 },
        { "label": "May 18", "value": 455 }, { "label": "May 25", "value": 371 }
      ] } },
    { "type": "confirmation", "id": "book", "props": {
      "title": "Hold the May 25 fare?", "source": "Suggested by the travel agent",
      "details": [{ "label": "Flight", "value": "TP 236, Newark to Lisbon" }],
      "lineItems": [{ "label": "Fare", "amount": 371 }], "total": 371, "confirmLabel": "Hold fare" } }
  ] }"#;

/// The spec cut part way through a bar's value: the finished bars draw, the one being written waits.
#[must_use]
pub fn cut() -> &'static str {
    r##"{ "type": "chart", "props": { "type": "bar", "title": "CI build time", "unit": "s",
      "data": [{ "label": "#1187", "value": 268 }, { "label": "#1188", "value": 251 }, { "label": "#1189", "value": 2"##
}

/// An A2UI surface: a column with a bound heading and a button that sends its context.
pub const A2UI: &str = r#"[
  { "surfaceUpdate": { "components": [
    { "id": "root", "component": { "Column": { "children": { "explicitList": ["title", "weather", "go"] } } } },
    { "id": "title", "component": { "Text": { "text": { "path": "/city" }, "usageHint": "h3" } } },
    { "id": "weather", "component": { "Weather": { "location": { "path": "/city" }, "temp": { "literalNumber": 21 },
      "condition": { "literalString": "partly-cloudy" }, "high": { "literalNumber": 24 }, "low": { "literalNumber": 14 } } } },
    { "id": "label", "component": { "Text": { "text": { "literalString": "Plan a day there" } } } },
    { "id": "go", "component": { "Button": { "child": "label",
      "action": { "name": "plan_day", "context": [{ "key": "city", "value": { "path": "/city" } }] } } } }
  ] } },
  { "dataModelUpdate": { "contents": [{ "key": "city", "valueString": "Lisbon" }] } },
  { "beginRendering": { "root": "root" } }
]"#;

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Generative UI renderer",
        "A model's spec drawn as widgets: validated, drawn while it streams, safe when it is wrong.",
        [
            example("Generative answer", gen_ui(GenUiProps::new(ANSWER))),
            example("Streaming spec", gen_ui(GenUiProps::new(cut()).streaming(true))),
            example("A2UI input", gen_ui(GenUiProps::new(A2UI))),
        ],
    )
    .into_element()
}

/// The page as it loads.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
