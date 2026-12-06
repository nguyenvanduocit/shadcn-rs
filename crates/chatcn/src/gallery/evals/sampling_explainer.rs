//! Sampling explainer gallery: a capital-city prompt at default settings, then sharp, flat and cut figures.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{SamplingCandidate, SamplingExplainerProps, SamplingValue, sampling_explainer};
use crate::gallery::{click_named, example, page_frame};

fn capital() -> Vec<SamplingCandidate> {
    vec![
        SamplingCandidate::new(" Canberra", 7.4),
        SamplingCandidate::new(" Sydney", 6.2),
        SamplingCandidate::new(" Melbourne", 5.1),
        SamplingCandidate::new(" a", 3.9),
        SamplingCandidate::new(" the", 3.5),
        SamplingCandidate::new(" Perth", 2.6),
    ]
}

/// The explainers.
pub fn render() -> Element {
    page_frame(
        "Sampling explainer",
        "How temperature and top P reshape the next token's chances.",
        [
            example(
                "Move temperature and top P, then sample",
                sampling_explainer(SamplingExplainerProps::new("The capital of Australia is", capital())),
            ),
            example(
                "Fixed figures: sharp at 0.3, flat at 1.6, and top P 0.8 cutting the tail",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(sampling_explainer(
                        SamplingExplainerProps::new("The capital of Australia is", capital())
                            .default_value(SamplingValue::new(0.3, 1.0))
                            .disabled(true),
                    ))
                    .child(sampling_explainer(
                        SamplingExplainerProps::new("The capital of Australia is", capital())
                            .default_value(SamplingValue::new(1.6, 1.0))
                            .disabled(true),
                    ))
                    .child(sampling_explainer(
                        SamplingExplainerProps::new("The capital of Australia is", capital())
                            .default_value(SamplingValue::new(1.0, 0.8))
                            .disabled(true),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Sample once.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "sampling-explainer-sample")?;
    s.frame("sampled")?;
    Ok(())
}
