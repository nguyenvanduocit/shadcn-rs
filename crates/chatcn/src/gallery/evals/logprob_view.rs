//! Logprob view gallery: a refund reply sure of the policy and unsure of the date and amount, then streaming, a
//! stricter threshold without the summary, waiting, and no log probabilities.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{LogprobStatus, LogprobToken, LogprobViewProps, logprob_view};
use crate::gallery::{click_named, example, page_frame};

fn t(token: &str, p: f64, top: &[(&str, f64)]) -> LogprobToken {
    LogprobToken::new(token, p.ln()).top(top.iter().map(|(k, q)| ((*k).to_owned(), q.ln())).collect())
}

/// The reply as tokens.
pub fn reply() -> Vec<LogprobToken> {
    vec![
        t("Your", 0.97, &[]),
        t(" refund", 0.95, &[]),
        t(" of", 0.92, &[]),
        t(" $", 0.88, &[(" €", 0.07)]),
        t("42", 0.41, &[("24", 0.22), ("40", 0.18), ("48", 0.09)]),
        t(" will", 0.93, &[]),
        t(" arrive", 0.81, &[(" reach", 0.12)]),
        t(" by", 0.9, &[]),
        t(" the", 0.86, &[]),
        t(" 14", 0.38, &[(" 15", 0.31), (" 12", 0.12)]),
        t("th", 0.96, &[]),
        t(",", 0.62, &[(".", 0.33)]),
        t(" as", 0.91, &[]),
        t(" our", 0.94, &[]),
        t(" 30", 0.97, &[]),
        t("-day", 0.95, &[]),
        t(" policy", 0.98, &[]),
        t(" allows", 0.72, &[(" requires", 0.15), (" says", 0.08)]),
        t(".", 0.99, &[]),
    ]
}

/// The views.
pub fn render() -> Element {
    let mut streaming = reply();
    streaming.truncate(9);
    page_frame(
        "Logprob view",
        "A reply shaded by token probability, with the alternatives on hover or focus.",
        [
            example(
                "Sure of the policy, unsure of the date and the amount",
                logprob_view(LogprobViewProps::new(reply()).default_active_index(Some(9))),
            ),
            example(
                "Streaming, a stricter threshold without the summary, waiting, and no log probabilities",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(20.0)
                    .child(logprob_view(
                        LogprobViewProps::new(streaming).status(LogprobStatus::Streaming),
                    ))
                    .child(logprob_view(
                        LogprobViewProps::new(reply()).threshold(0.8).hide_summary(true),
                    ))
                    .child(logprob_view(
                        LogprobViewProps::new(Vec::new()).status(LogprobStatus::Streaming),
                    ))
                    .child(logprob_view(LogprobViewProps::new(Vec::new()))),
            ),
        ],
    )
    .into_element()
}

/// Open a token's card.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "logprob-view-token")?;
    s.frame("card")?;
    Ok(())
}
