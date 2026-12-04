//! Schema display: an invoice endpoint with a path parameter, a request body and a response; then a tool's input
//! with every level open, and an endpoint that returns nothing.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::Json;
use crate::code::{HttpMethod, SchemaDisplayProps, SchemaParameter, schema_display};
use crate::gallery::{click_named, example, page_frame};

fn invoice() -> Json {
    serde_json::json!({
        "type": "object",
        "required": ["amount", "currency"],
        "properties": {
            "amount": { "type": "integer", "description": "In the smallest currency unit." },
            "currency": { "type": "string", "enum": ["usd", "eur", "gbp"], "default": "usd" },
            "due_date": { "type": "string", "format": "date" },
            "lines": { "type": "array", "items": { "type": "object", "required": ["description", "quantity"],
                "properties": {
                    "description": { "type": "string" },
                    "quantity": { "type": "integer", "default": 1 },
                    "tax": { "type": "object", "properties": { "rate": { "type": "number" }, "inclusive": { "type": "boolean" } } }
                } } },
            "memo": { "type": "string", "nullable": true }
        }
    })
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = schema_display(
            SchemaDisplayProps::endpoint(HttpMethod::Post, "/v1/customers/{customer_id}/invoices")
                .description(Some("Create a draft invoice for a customer.".to_owned()))
                .parameters(vec![
                    SchemaParameter::new("customer_id", "path").required(true).description(Some("The customer's id.".to_owned())),
                    SchemaParameter::new("Idempotency-Key", "header"),
                ])
                .request_body(Some(invoice()))
                .response_body(Some(serde_json::json!({
                    "type": "object",
                    "properties": { "id": { "type": "string" }, "status": { "type": "string", "enum": ["draft", "open"] } }
                }))),
        );
        let states = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(div().width(420.0).child(schema_display(
                SchemaDisplayProps::tool("search_docs", serde_json::json!({
                    "type": "object", "required": ["query"],
                    "properties": { "query": { "type": "string" }, "filters": { "type": "object",
                        "properties": { "section": { "type": "string", "enum": ["api", "guides"] } } } }
                }))
                .default_depth(9),
            )))
            .child(div().width(420.0).child(schema_display(
                SchemaDisplayProps::endpoint(HttpMethod::Delete, "/v1/invoices/{invoice_id}")
                    .parameters(vec![SchemaParameter::new("invoice_id", "path").required(true)]),
            )));
        page_frame(
            "Schema display",
            "An endpoint or a tool's input as its fields: types, required, allowed values and defaults.",
            [example("Schema display", div().width(620.0).child(demo)), example("States", states)],
        )
    })
    .into_element()
}

/// Fold the lines.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "schema-field-fold")?;
    s.frame("folded")?;
    Ok(())
}
