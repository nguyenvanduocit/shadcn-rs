//! Confusion matrix gallery: a six class intent classifier drilled into its worst confusion, a binary one as recall,
//! and the loading, empty and error states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{ConfusionExample, ConfusionMatrixProps, ConfusionNormalize, confusion_matrix};
use crate::gallery::{click_named, example, page_frame};

fn intents() -> ConfusionMatrixProps {
    let labels = ["Refund", "Exchange", "Late delivery", "Damaged", "Login", "Other"];
    ConfusionMatrixProps::new(
        labels.iter().map(|s| (*s).to_owned()).collect(),
        vec![
            vec![205, 34, 3, 8, 0, 5],
            vec![16, 170, 2, 9, 0, 4],
            vec![2, 1, 251, 5, 1, 10],
            vec![12, 20, 6, 128, 0, 5],
            vec![0, 0, 2, 0, 190, 7],
            vec![6, 5, 13, 4, 10, 121],
        ],
    )
    .examples(vec![(
        (0, 1),
        vec![
            ConfusionExample::new(
                "t1",
                "These boots pinch. I would rather have the money back than a bigger pair.",
            )
            .confidence(Some(0.57))
            .note(Some("Talks about size, which the model links to swaps.".into())),
            ConfusionExample::new(
                "t2",
                "Could I return the green mug? It clashes with the rest of the set.",
            )
            .confidence(Some(0.63)),
            ConfusionExample::new("t3", "Sending both chairs back. Please refund my card.").confidence(Some(0.52)),
        ],
    )])
}

/// The matrices.
pub fn render() -> Element {
    page_frame(
        "Confusion matrix",
        "Where a classifier gets classes mixed up, with the cases behind any cell.",
        [
            example("A ticket intent classifier", confusion_matrix(intents())),
            example(
                "Binary, as recall",
                confusion_matrix(
                    ConfusionMatrixProps::new(vec!["Safe".into(), "Unsafe".into()], vec![vec![912, 21], vec![43, 324]])
                        .default_normalize(ConfusionNormalize::Recall),
                ),
            ),
            example(
                "Loading, empty and error",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(confusion_matrix(ConfusionMatrixProps::default().loading(true)))
                    .child(confusion_matrix(ConfusionMatrixProps::default()))
                    .child(confusion_matrix(
                        ConfusionMatrixProps::default()
                            .error(Some(
                                "The eval stopped: four cases have no label. Label or drop them, then run again."
                                    .into(),
                            ))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Drill into the worst confusion, then switch to recall.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "confusion-matrix-most-confused")?;
    s.frame("drilled")?;
    click_named(s, "confusion-matrix-close")?;
    s.frame("closed")?;
    Ok(())
}
