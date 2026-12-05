//! Grounding meter gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    GroundedSentence, GroundingMeterProps, GroundingSupport, GroundingVariant, grounded_text, grounding_meter,
};

fn answer() -> Vec<GroundedSentence> {
    let s = |t: &str, support, sources: &[&str]| {
        GroundedSentence::new(t, support).sources(sources.iter().map(|x| (*x).to_owned()).collect())
    };
    vec![
        s(
            "Revenue grew 18% year over year in Q3, to 4.2 million.",
            GroundingSupport::Supported,
            &["1"],
        ),
        s(
            "Most of the growth came from the new usage based plan.",
            GroundingSupport::Supported,
            &["1", "3"],
        ),
        s(
            "Churn fell to 2.1%, the lowest since launch.",
            GroundingSupport::Partial,
            &["2"],
        ),
        s(
            "The sales team doubled in the same quarter.",
            GroundingSupport::Unsupported,
            &[],
        ),
        s("Gross margin held at 71%.", GroundingSupport::Supported, &["1"]),
    ]
}

/// The answer and its meter sharing one highlight; the compact footer; all and nothing grounded.
pub fn render() -> Element {
    let active = Signal::new(None::<usize>);
    let all = |support| {
        answer()
            .into_iter()
            .map(|mut s| {
                s.support = support;
                s
            })
            .collect::<Vec<_>>()
    };
    page_frame(
        "Grounding meter",
        "Five sentences: three backed, one partly, one with no source.",
        [
            example(
                "Answer and meter",
                gui::div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .max_width(512.0)
                    .child(grounded_text(GroundingMeterProps::default().sentences(answer())).active(active))
                    .child(
                        grounding_meter(GroundingMeterProps::default().sentences(answer()))
                            .active(active)
                            .on_select(|_| {}),
                    ),
            ),
            example(
                "Checking the third sentence",
                grounding_meter(GroundingMeterProps::default().sentences(answer()).checked(Some(2))),
            ),
            example(
                "Compact",
                grounding_meter(
                    GroundingMeterProps::default()
                        .sentences(answer())
                        .variant(GroundingVariant::Compact),
                ),
            ),
            example(
                "Fully grounded",
                grounding_meter(GroundingMeterProps::default().sentences(all(GroundingSupport::Supported))),
            ),
            example(
                "Nothing grounded",
                grounding_meter(GroundingMeterProps::default().sentences(all(GroundingSupport::Unsupported))),
            ),
        ],
    )
    .into_element()
}

/// Choose a sentence on the meter.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "grounding-meter-segment")?;
    s.frame("chosen")?;
    Ok(())
}
