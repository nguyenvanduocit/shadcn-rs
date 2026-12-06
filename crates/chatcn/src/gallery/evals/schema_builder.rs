//! Schema builder gallery: a returns triage schema, then a response that fails the check, fields that need fixing,
//! and no fields yet.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{SchemaBuilderProps, SchemaField, SchemaFieldType, SchemaTab, schema_builder};
use crate::gallery::{click_named, example, page_frame};

fn triage() -> Vec<SchemaField> {
    vec![
        SchemaField::new("decision", "decision", SchemaFieldType::Enum)
            .options(vec!["refund".into(), "exchange".into(), "store_credit".into()])
            .description(Some("What to offer the customer.".into())),
        SchemaField::new("reason", "reason", SchemaFieldType::String),
        SchemaField::new("items", "items", SchemaFieldType::Array)
            .items(SchemaFieldType::Object)
            .fields(vec![
                SchemaField::new("sku", "sku", SchemaFieldType::String).example(Some("JKT-0042-M".into())),
                SchemaField::new("qty", "qty", SchemaFieldType::Integer),
            ]),
        SchemaField::new("customer_email", "customer_email", SchemaFieldType::String).required(false),
    ]
}

const BAD: &str = r#"{
  "decision": "keep",
  "reason": "Wrong size",
  "items": [{ "sku": "JKT-0042-M", "qty": 1.5 }],
  "priority": "high"
}"#;

/// The builders.
pub fn render() -> Element {
    page_frame(
        "Schema builder",
        "A JSON Schema for structured output, with an example and a check for real responses.",
        [
            example(
                "A returns triage schema with allowed values, a list of objects and an optional email",
                schema_builder(SchemaBuilderProps::new(triage()).title("ReturnTriage".into())),
            ),
            example(
                "A response that fails the check, fields that need fixing, and no fields yet",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(schema_builder(
                        SchemaBuilderProps::new(triage())
                            .default_tab(SchemaTab::Check)
                            .default_output(BAD.into()),
                    ))
                    .child(schema_builder(SchemaBuilderProps::new(vec![
                        SchemaField::new("x", "", SchemaFieldType::String),
                        SchemaField::new("y", "status", SchemaFieldType::Enum),
                        SchemaField::new("z", "address", SchemaFieldType::Object),
                    ])))
                    .child(schema_builder(SchemaBuilderProps::new(Vec::new()))),
            ),
        ],
    )
    .into_element()
}

/// Show the schema.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "schema-builder-tab-schema")?;
    s.frame("schema")?;
    Ok(())
}
