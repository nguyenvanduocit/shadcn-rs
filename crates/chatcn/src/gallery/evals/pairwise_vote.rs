//! Pairwise vote gallery: a blind vote, a tie with names shown, and both bad.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{PairwiseChoice, PairwiseVoteProps, pairwise_vote};
use crate::gallery::{click_named, example, page_frame};

fn pair() -> PairwiseVoteProps {
    PairwiseVoteProps::new(
        "Open the order, choose Return, and print the label. Refunds reach your card three to five days after the parcel \
         is scanned.",
        "You can return it. Just send it back and we will sort the refund once it arrives.",
    )
    .prompt(Some("How do I return a jacket I bought last week?".into()))
    .names(("Model north".into(), "Model south".into()))
}

/// The votes.
pub fn render() -> Element {
    page_frame(
        "Pairwise vote",
        "Two answers, A against B, with a tie and both bad; names appear after the vote.",
        [
            example("Blind A versus B; vote with 1 to 4", pairwise_vote(pair())),
            example(
                "Tie with names, and both bad",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(pairwise_vote(
                        pair().default_value(Some(PairwiseChoice::Tie)).reveal_names(true),
                    ))
                    .child(pairwise_vote(pair().default_value(Some(PairwiseChoice::BothBad)))),
            ),
        ],
    )
    .into_element()
}

/// Vote A.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "pairwise-vote-option")?;
    s.frame("voted")?;
    Ok(())
}
