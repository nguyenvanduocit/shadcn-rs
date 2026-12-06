//! Prompt variables gallery: a returns prompt with two test values still empty, then empty, every value set in
//! preview, and read only.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{PromptVariableInfo, PromptVariablesProps, PromptVariablesView, prompt_variables};
use crate::gallery::{click_named, example, page_frame};

const RETURNS: &str = "You help customers of {{shop}} with returns.\n\
Order {{order_id}} was delivered on {{delivered_on}}. The customer says: {{message}}\n\
Answer in a {{tone:calm}} tone and quote the {{policy_days}}-day policy.";

fn values(all: bool) -> Vec<(String, String)> {
    let mut v = vec![
        ("shop".to_owned(), "Northwind".to_owned()),
        ("order_id".to_owned(), "48213".to_owned()),
        ("message".to_owned(), "The jacket is too small.".to_owned()),
    ];
    if all {
        v.push(("delivered_on".to_owned(), "2 December".to_owned()));
        v.push(("policy_days".to_owned(), "30".to_owned()));
    }
    v
}

fn details() -> Vec<(String, PromptVariableInfo)> {
    vec![
        (
            "message".to_owned(),
            PromptVariableInfo::new()
                .multiline(true)
                .description(Some("The customer's own words.".into())),
        ),
        (
            "delivered_on".to_owned(),
            PromptVariableInfo::new().example(Some("2 December".into())),
        ),
    ]
}

/// The editors.
pub fn render() -> Element {
    page_frame(
        "Prompt variables",
        "Variables in a prompt template, a test value for each, and the filled prompt.",
        [
            example(
                "A returns prompt with two test values still empty",
                prompt_variables(
                    PromptVariablesProps::new(RETURNS)
                        .default_values(values(false))
                        .variables(details()),
                ),
            ),
            example(
                "Empty, every value set in preview, and read only",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(20.0)
                    .child(prompt_variables(PromptVariablesProps::new("")))
                    .child(prompt_variables(
                        PromptVariablesProps::new(RETURNS)
                            .default_values(values(true))
                            .default_view(PromptVariablesView::Preview),
                    ))
                    .child(prompt_variables(
                        PromptVariablesProps::new(RETURNS)
                            .default_values(values(true))
                            .read_only(true),
                    )),
            ),
        ],
    )
    .into_element()
}

/// See the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "prompt-variables-preview")?;
    s.frame("preview")?;
    Ok(())
}
