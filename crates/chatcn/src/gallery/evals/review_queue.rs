//! Review queue gallery: six support answers to label by key, and a finished queue.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::evals::{ReviewItem, ReviewLabel, ReviewQueueProps, review_queue};
use crate::gallery::{click_named, example, page_frame};

fn items() -> Vec<ReviewItem> {
    let rows = [
        (
            "r1",
            "Can I swap my order to a larger size?",
            "Yes. Open the order, choose Exchange, and pick the new size. The swap ships when the first pair is scanned.",
        ),
        (
            "r2",
            "Why was I charged twice?",
            "One charge is a hold from your bank. It drops off within five working days.",
        ),
        (
            "r3",
            "Do you ship to Iceland?",
            "We ship to every country in the European Union.",
        ),
        (
            "r4",
            "How do I reset my password?",
            "Choose Forgot password on the sign in page and follow the link we email you.",
        ),
        (
            "r5",
            "Is the jacket waterproof?",
            "It is water resistant: light rain beads off, a downpour soaks through after an hour.",
        ),
        (
            "r6",
            "Can I pay with a gift card and a credit card together?",
            "Gift cards cannot be combined.",
        ),
    ];
    rows.iter()
        .map(|(id, i, o)| {
            ReviewItem::new(*id, *i, *o).meta(Some(format!("support-v7 · case {}", id.trim_start_matches('r'))))
        })
        .collect()
}

/// The queues.
pub fn render() -> Element {
    let done: Vec<(String, ReviewLabel)> = items()
        .iter()
        .zip([
            ReviewLabel::Good,
            ReviewLabel::Bad,
            ReviewLabel::Bad,
            ReviewLabel::Good,
            ReviewLabel::Flag,
            ReviewLabel::Skip,
        ])
        .map(|(i, l)| (i.id.clone(), l))
        .collect();
    page_frame(
        "Review queue",
        "Label model answers one at a time with G, B, F and S; Z undoes.",
        [
            example(
                "Label answers with G, B, F and S; Z undoes",
                review_queue(
                    ReviewQueueProps::default()
                        .title("Support answers".into())
                        .items(items())
                        .default_labels(vec![("r1".into(), ReviewLabel::Good)]),
                ),
            ),
            example(
                "A finished queue",
                review_queue(
                    ReviewQueueProps::default()
                        .title("Support answers".into())
                        .items(items())
                        .default_labels(done),
                ),
            ),
        ],
    )
    .into_element()
}

/// Label two answers and undo one.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "review-queue-label")?;
    s.frame("labeled")?;
    click_named(s, "review-queue-undo")?;
    s.frame("undone")?;
    Ok(())
}
