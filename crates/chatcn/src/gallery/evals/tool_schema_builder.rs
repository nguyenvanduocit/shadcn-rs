//! Tool schema builder gallery: a flight search tool, then empty, errors to fix, and a read only signature.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{
    ToolDefinition, ToolParam, ToolParamType, ToolSchemaBuilderProps, ToolSchemaView, tool_schema_builder,
};
use crate::gallery::{click_named, example, page_frame};

fn flights() -> ToolDefinition {
    ToolDefinition::new("search_flights", "Find flights between two airports on a date.").params(vec![
        ToolParam::new("origin", "origin", ToolParamType::String)
            .required(true)
            .description("Departure airport as an IATA code, such as LIS.".into()),
        ToolParam::new("destination", "destination", ToolParamType::String)
            .required(true)
            .description("Arrival airport as an IATA code.".into()),
        ToolParam::new("date", "date", ToolParamType::String)
            .required(true)
            .description("Day of travel, YYYY-MM-DD.".into()),
        ToolParam::new("cabin", "cabin", ToolParamType::Enum)
            .options(vec!["economy".into(), "premium".into(), "business".into()])
            .description("Cabin class.".into()),
        ToolParam::new("max_stops", "max_stops", ToolParamType::Integer).description("Most stops allowed.".into()),
    ])
}

fn broken() -> ToolDefinition {
    ToolDefinition::new("refundOrder", "").params(vec![
        ToolParam::new("a", "order_id", ToolParamType::String)
            .required(true)
            .description("The order.".into()),
        ToolParam::new("b", "order_id", ToolParamType::Integer),
        ToolParam::new("c", "reason", ToolParamType::Enum).description("Why.".into()),
    ])
}

/// The builders.
pub fn render() -> Element {
    page_frame(
        "Tool schema builder",
        "A tool definition as a parameter table, with its JSON schema live beside it.",
        [
            example(
                "A flight search tool: focus a row and its lines light up",
                tool_schema_builder(ToolSchemaBuilderProps::new(flights())),
            ),
            example(
                "Empty, errors to fix, and a read only signature",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(tool_schema_builder(ToolSchemaBuilderProps::new(
                        ToolDefinition::default(),
                    )))
                    .child(tool_schema_builder(ToolSchemaBuilderProps::new(broken())))
                    .child(
                        div().width(420.0).child(tool_schema_builder(
                            ToolSchemaBuilderProps::new(flights())
                                .default_view(ToolSchemaView::Signature)
                                .read_only(true),
                        )),
                    ),
            ),
        ],
    )
    .into_element()
}

/// Add a parameter.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "tool-schema-builder-add")?;
    s.frame("added")?;
    Ok(())
}
