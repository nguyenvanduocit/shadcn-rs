//! Model compare gallery: four models on one returns prompt, then mid run with a failure, a cheaper baseline, and
//! nothing added yet.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{CompareColumn, CompareStatus, ModelCompareProps, model_compare};
use crate::gallery::{click_named, example, page_frame};

const PROMPT: &str = "A customer wants to return a jacket bought 34 days ago. Our policy is 30 days. Reply.";

const ANSWER: &str = "Thanks for reaching out. Our return window is **30 days**, so this order is just past it.\n\n\
As a one-time courtesy we can offer store credit for the full amount. Would that work for you?";

fn four() -> Vec<CompareColumn> {
    vec![
        CompareColumn::new("large", "Model large")
            .detail(Some("Provider A".into()))
            .text(ANSWER.into())
            .ttft_ms(Some(420.0))
            .duration_ms(Some(2_840.0))
            .output_tokens(Some(64))
            .cost_usd(Some(0.0124)),
        CompareColumn::new("mid", "Model mid")
            .detail(Some("Provider A".into()))
            .text(ANSWER.into())
            .ttft_ms(Some(260.0))
            .duration_ms(Some(1_610.0))
            .output_tokens(Some(58))
            .cost_usd(Some(0.0031)),
        CompareColumn::new("fast", "Model fast")
            .detail(Some("Provider B".into()))
            .text("Sorry, the 30-day window has passed. We can offer store credit instead.".into())
            .ttft_ms(Some(140.0))
            .duration_ms(Some(720.0))
            .output_tokens(Some(19))
            .cost_usd(Some(0.0006)),
        CompareColumn::new("open", "Model open")
            .detail(Some("Self-hosted".into()))
            .text(ANSWER.into())
            .ttft_ms(Some(610.0))
            .duration_ms(Some(3_900.0))
            .output_tokens(Some(81))
            .cost_usd(Some(0.0009)),
    ]
}

/// The compares.
pub fn render() -> Element {
    let mut mid = four();
    if let Some(c) = mid.get_mut(1) {
        *c = c
            .clone()
            .status(CompareStatus::Streaming)
            .text("Thanks for reaching out. Our return".into())
            .duration_ms(None)
            .cost_usd(None)
            .output_tokens(None);
    }
    if let Some(c) = mid.get_mut(3) {
        *c = c.clone().status(CompareStatus::Error).error(Some(
            "The endpoint timed out after 30 s. Retry, or check the server.".into(),
        ));
    }
    page_frame(
        "Model compare",
        "One prompt across models, measured against a baseline.",
        [
            example(
                "Four models answer the same returns prompt",
                model_compare(
                    ModelCompareProps::new(four())
                        .prompt(Some(PROMPT.into()))
                        .on_remove(|_| {}),
                ),
            ),
            example(
                "Mid run with one failure, against a cheaper baseline, and nothing added yet",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(model_compare(
                        ModelCompareProps::new(mid).body_height(160.0).on_retry(|_| {}),
                    ))
                    .child(model_compare(
                        ModelCompareProps::new(four().into_iter().take(3).collect())
                            .default_baseline_id(Some("mid".into()))
                            .body_height(160.0),
                    ))
                    .child(model_compare(ModelCompareProps::new(Vec::new()))),
            ),
        ],
    )
    .into_element()
}

/// Pick another baseline.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "model-compare-baseline")?;
    s.frame("baseline")?;
    Ok(())
}
