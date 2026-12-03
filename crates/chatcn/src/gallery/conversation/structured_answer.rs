//! Structured answer: a studio budget whose figures land while the prose streams, then every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div, text};

use super::stack;
use crate::conversation::{FollowUp, StructuredFact, StructuredStatus, structured_answer};
use crate::gallery::{example, page_frame};

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .width(430.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

fn fact(label: &str, value: &str, unit: Option<&str>, note: Option<&str>) -> StructuredFact {
    StructuredFact::of(label, value)
        .unit(unit.map(str::to_owned))
        .note(note.map(str::to_owned))
}

fn studio() -> Vec<StructuredFact> {
    vec![
        fact(
            "Studio rent",
            "€1,850",
            Some("a month"),
            Some("60 m² in Bonfim, with service charges"),
        ),
        fact(
            "Payroll",
            "€11,400",
            Some("a month"),
            Some("Three designers with social security"),
        ),
        fact(
            "Software and kit",
            "€640",
            Some("a month"),
            Some("Licences, cloud, one plotter lease"),
        ),
        fact("Six months", "€83,000", None, Some("Including a 10 percent buffer")),
    ]
}

const PROSE: &str = "Payroll is most of it. Three mid level designers in Porto earn around €2,600 gross each, and \
                     employer social security adds about 23.75 percent. Budget the buffer for the first two months, \
                     when invoices are paid at 60 days and nothing has come in yet.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // The demo: figures land one by one, then the follow ups, then it is done.
        let landed = Signal::new(0_usize);
        for (i, ms) in [400_u64, 700, 1_000, 1_300].into_iter().enumerate() {
            let _t = clock::after(Duration::from_millis(ms), move || landed.set(i.saturating_add(1)));
        }
        let facts = move || {
            let n = landed.get();
            studio()
                .into_iter()
                .enumerate()
                .map(|(i, f)| if i < n { f } else { StructuredFact::new(f.label) })
                .collect::<Vec<_>>()
        };
        let demo = structured_answer()
            .title(Some(
                "About €14,000 a month, or €83,000 for a six month runway".to_owned(),
            ))
            .facts(facts)
            .status(move || {
                if landed.get() < 4 {
                    StructuredStatus::Streaming
                } else {
                    StructuredStatus::Done
                }
            })
            .follow_ups(move || {
                if landed.get() < 4 {
                    Vec::new()
                } else {
                    vec![
                        FollowUp::new("What changes if one designer is a freelancer?"),
                        FollowUp::new("Compare Bonfim with a desk in a shared studio"),
                        FollowUp::new("Draft a six month cash flow table"),
                    ]
                }
            })
            .child(text(PROSE));
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(40.0)
            .child(labelled(
                "Facts still coming",
                structured_answer()
                    .title(Some("Yes, with a work visa".to_owned()))
                    .facts(vec![
                        StructuredFact::of("Processing", "60 days"),
                        StructuredFact::new("Fee"),
                        StructuredFact::new("Valid for"),
                    ])
                    .status(StructuredStatus::Streaming)
                    .expected_follow_ups(0),
            ))
            .child(labelled(
                "Two facts",
                structured_answer()
                    .title(Some("The 07:12 is the last train that makes the connection".to_owned()))
                    .facts(vec![
                        fact("Leaves", "07:12", None, Some("Platform 4, Campanhã")),
                        fact("Change in Coimbra", "9", Some("min"), Some("Same platform")),
                    ])
                    .follow_ups(vec![
                        FollowUp::new("Is there a later bus?"),
                        FollowUp::new("Book a seat on the 07:12"),
                    ])
                    .child(text(
                        "The next one, at 07:40, arrives four minutes after the Lisbon train leaves.",
                    )),
            ))
            .child(labelled(
                "Three facts, no title",
                structured_answer()
                    .facts(vec![
                        fact("Flour", "1 kg", None, Some("Type 65")),
                        fact("Water", "720", Some("g"), Some("72 percent")),
                        fact("Salt", "21", Some("g"), None),
                    ])
                    .child(text(
                        "Mix the water in two steps and hold back 50 g until the dough has come together.",
                    )),
            ))
            .child(labelled(
                "Stopped before it finished",
                structured_answer()
                    .title(Some("About €14,000 a month".to_owned()))
                    .facts(vec![
                        fact("Rent", "€1,850", Some("a month"), None),
                        fact("Payroll", "€11,400", Some("a month"), None),
                    ])
                    .status(StructuredStatus::Error)
                    .on_retry(|| {})
                    .child(text(
                        "Payroll is most of it. Three mid level designers in Porto earn around",
                    )),
            ))
            .child(labelled(
                "Long values and notes",
                structured_answer()
                    .title(Some(
                        "The renovation fits the grant, if the windows are part of it".to_owned(),
                    ))
                    .facts(vec![
                        fact(
                            "Grant ceiling",
                            "€12,500",
                            None,
                            Some("Per dwelling, 85 percent of eligible cost"),
                        ),
                        fact(
                            "Eligible",
                            "Windows, insulation",
                            None,
                            Some("Heat pumps only with an energy certificate"),
                        ),
                        fact(
                            "Deadline",
                            "30 June",
                            None,
                            Some("Applications close at 17:00 Lisbon time"),
                        ),
                        fact(
                            "Paid out",
                            "90 days",
                            Some("after works"),
                            Some("Against paid invoices"),
                        ),
                    ]),
            ));
        page_frame(
            "Structured answer",
            "An answer laid out like a magazine page: the one line answer, the key facts, the prose, then where to go \
             next.",
            [
                example("Studio plan", div().width(620.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// The figures settling in, then the finished answer.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("streaming")?;
    s.wait(Duration::from_millis(1_500));
    s.frame("done")?;
    Ok(())
}
