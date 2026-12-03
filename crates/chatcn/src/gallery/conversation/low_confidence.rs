//! Low confidence: a tenancy answer with two unsure parts, then every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div};

use super::stack;
use crate::conversation::{LowConfidencePart, Unsure, UnsureAction, low_confidence};
use crate::gallery::{example, page_frame};

fn t(words: &str) -> LowConfidencePart {
    LowConfidencePart::text(words)
}

fn u(words: &str, reason: &str) -> LowConfidencePart {
    LowConfidencePart::unsure(Unsure::new(words, reason))
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .width(400.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

fn train() -> Vec<LowConfidencePart> {
    vec![
        t("The first train to Coimbra leaves at "),
        u(
            "07:40",
            "The timetable changes on 1 November; the winter times are not out yet.",
        ),
        t(" from Campanhã."),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let lease = low_confidence(vec![
            t("Yes. Clause 14.2 lets you end the lease early with 60 days written notice once you have lived there 12 \
               months, so the earliest you can leave is "),
            u(
                "31 August",
                "The lease was signed on 1 July, but the move in date on page 1 is 15 July. Counted from the move in, \
                 the earliest date is 14 September.",
            ),
            t(". The break fee is one month of rent, and "),
            u(
                "the deposit comes back within 30 days",
                "Clause 9 says 30 days and the annex says 45. The annex was signed later, which usually wins.",
            ),
            t(" of the inspection."),
        ]);
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(32.0)
            .child(labelled("One part", low_confidence(train())))
            .child(labelled(
                "Several parts",
                low_confidence(vec![
                    t("The bridge opened in "),
                    u("1886", "Sources give 1886 and 1887; the second is when the toll ended."),
                    t(", was designed by "),
                    u("Théophile Seyrig", "Some sources credit Gustave Eiffel's firm instead."),
                    t(" and carries the metro on its "),
                    u("upper deck", "The lower deck carries cars; the metro line is not named here."),
                    t("."),
                ]),
            ))
            .child(labelled("Markings off", low_confidence(train()).default_marked(false)))
            .child(labelled(
                "Still streaming",
                low_confidence(vec![
                    t("Allow "),
                    u("40 minutes", "The crossing time depends on the tide."),
                    t(" for the crossing, then the bus"),
                ])
                .streaming(true),
            ))
            .child(labelled(
                "A long reason with a way to check",
                low_confidence(vec![
                    t("The grant covers "),
                    LowConfidencePart::unsure(
                        Unsure::new(
                            "staff, travel and equipment",
                            "The call text lists staff and travel. Equipment appears only in the FAQ, which is not \
                             binding, and the 2025 call left it out. Ask the programme office before you budget it.",
                        )
                        .action(Some(UnsureAction::new("Open the call text", || {}))),
                    ),
                    t(" up to 60 000 euros."),
                ]),
            ))
            .child(labelled(
                "Nothing uncertain",
                low_confidence(vec![t("The grant covers staff and travel up to 60 000 euros.")]),
            ));
        page_frame(
            "Low confidence",
            "The parts of an answer the model is unsure about, marked quietly, with the reason on hover or focus and \
             a line that steps through them.",
            [example("Tenancy answer", lease.into_element()), example("States", states.into_element())],
        )
    })
    .into_element()
}

/// The answer, then Review stepping to the first part with its reason open.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "low-confidence-review")?;
    s.wait(Duration::from_millis(200));
    s.frame("reviewing")?;
    Ok(())
}
