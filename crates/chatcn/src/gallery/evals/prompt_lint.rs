//! Prompt lint gallery: a store support prompt with a conflict, vague words and no output format; a clean prompt, an
//! empty one, a read only one, and a custom rule.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{LintIssue, LintSeverity, PromptLintProps, prompt_lint};
use crate::gallery::{click_named, example, page_frame};

const SUPPORT: &str = "You are the support assistant for a shoe store. Be concise. Explain everything about \
the return policy in detail. Try to answer a few questions about sizing if possible. NEVER mention competitors.";

/// The editors.
pub fn render() -> Element {
    page_frame(
        "Prompt lint",
        "A prompt editor with warnings for conflicting rules, vague words, a missing format and shouting.",
        [
            example(
                "A store support prompt with a conflict, vague words and no output format",
                prompt_lint(PromptLintProps::new("System prompt").default_value(SUPPORT.into())),
            ),
            example(
                "No issues, empty, read only and a custom rule",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(prompt_lint(
                        PromptLintProps::new("Clean").default_value("Answer in one short paragraph.".into()),
                    ))
                    .child(prompt_lint(
                        PromptLintProps::new("Empty").placeholder("You are a careful assistant that…".into()),
                    ))
                    .child(prompt_lint(
                        PromptLintProps::new("Read only")
                            .default_value(SUPPORT.into())
                            .read_only(true),
                    ))
                    .child(prompt_lint(
                        PromptLintProps::new("With a house rule")
                            .default_value("Reply with a list. Mention ACME Corp when relevant.".into())
                            .rule(|t| {
                                t.find("ACME Corp")
                                    .map(|at| {
                                        LintIssue::new(
                                            "brand",
                                            LintSeverity::Error,
                                            at,
                                            at.saturating_add("ACME Corp".len()),
                                            "Use the brand name “Acme”",
                                        )
                                        .detail("The style guide spells the company Acme, without Corp.".into())
                                        .fix(Some("Acme".into()))
                                    })
                                    .into_iter()
                                    .collect()
                            }),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Fix the first issue that has a fix.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "prompt-lint-fix")?;
    s.frame("fixed")?;
    Ok(())
}
