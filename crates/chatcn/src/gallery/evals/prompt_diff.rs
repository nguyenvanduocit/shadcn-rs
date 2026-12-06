//! Prompt diff gallery: v13 to v14 with a variable added and one removed, then a long prompt side by side with
//! unchanged text folded, a spacing only change and nothing to compare.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{PromptDiffProps, PromptDiffView, prompt_diff};
use crate::gallery::{click_named, example, page_frame};

const V13: &str = "You are the support agent for {{shop}}. Greet {{name}} by first name.\n\
Refunds take five business days to clear once the parcel is back. Never promise a date.\n\
Answer in two short paragraphs.";
const V14: &str = "You are the support agent for {{shop}}. Greet the customer warmly.\n\
Refunds take up to ten business days after the parcel arrives at {{warehouse}}. Never promise a date.\n\
Answer in two short paragraphs.";

fn long(tail: &str) -> String {
    let body = "Read the order history before you answer and check the carrier status for every open parcel. \
Quote the policy by its section number and link the page the customer can keep. Keep a calm tone even when the \
customer is upset, and never blame the carrier or the warehouse team for a delay. ";
    format!("{body}{body}{tail}")
}

/// The diffs.
pub fn render() -> Element {
    page_frame(
        "Prompt diff",
        "A word level diff of two prompts that keeps variables whole.",
        [
            example(
                "v13 to v14: a variable added, one removed and the policy reworded",
                prompt_diff(
                    PromptDiffProps::new(V13, V14)
                        .before_label("v13".into())
                        .after_label("v14".into()),
                ),
            ),
            example(
                "Side by side with unchanged text folded, a spacing only change, and nothing to compare",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(prompt_diff(
                        PromptDiffProps::new(long("Escalate refunds over 200."), long("Escalate refunds over 500."))
                            .default_view(PromptDiffView::Split),
                    ))
                    .child(prompt_diff(
                        PromptDiffProps::new("Answer briefly.  Cite the policy.", "Answer briefly.\nCite the policy.")
                            .default_ignore_whitespace(true),
                    ))
                    .child(prompt_diff(PromptDiffProps::new("", ""))),
            ),
        ],
    )
    .into_element()
}

/// Switch to split.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "prompt-diff-split")?;
    s.frame("split")?;
    Ok(())
}
