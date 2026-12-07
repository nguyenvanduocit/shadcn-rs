//! Three agents from one header: confirm, stop and read the receipt. And the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{
    KeptChange, RunningAgent, StopAllPhase, StopAllProps, StopAllResult, StopAllSize, StopAllVariant, stop_all,
};

fn agents() -> Vec<RunningAgent> {
    vec![
        RunningAgent::new("inbox", "Inbox triage", "Archiving newsletters older than 30 days"),
        RunningAgent::new("notes", "Release notes", "Writing CHANGELOG.md for v2.8.0"),
        RunningAgent::new("vendor", "Vendor outreach", "Sending quote request 3 of 5"),
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Stop all",
            "Emergency stop for every running agent, with a confirm and a receipt.",
            [
                example(
                    "Confirm, stop, read the receipt",
                    div().max_width(Length::Px(720.0)).child(stop_all(
                        StopAllProps::new(agents())
                            .variant(StopAllVariant::Bar)
                            .shortcut(Some("⇧ Esc".to_owned()))
                            .on_stop(|ids, reply| {
                                let stopped: Vec<String> = ids.into_iter().filter(|i| i != "vendor").collect();
                                reply.done(
                                    StopAllResult::new(stopped)
                                        .rolled_back(vec!["Moved 214 newsletters back to the inbox".to_owned()])
                                        .kept(vec![KeptChange::new(
                                            "Quote request 3 was sent",
                                            "Email cannot be unsent",
                                        )]),
                                );
                            }),
                    )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Bar, confirming",
                            stop_all(
                                StopAllProps::new(agents())
                                    .variant(StopAllVariant::Bar)
                                    .default_phase(StopAllPhase::Confirm),
                            ),
                        ))
                        .child(labelled(
                            "Stop fails",
                            stop_all(
                                StopAllProps::new(vec![RunningAgent::new(
                                    "vendor",
                                    "Vendor outreach",
                                    "Sending quote request 3 of 5",
                                )])
                                .variant(StopAllVariant::Bar)
                                .on_stop(|_, reply| reply.failed("The agent host did not answer.")),
                            ),
                        ))
                        .child(labelled(
                            "Sizes and nothing running",
                            div()
                                .display(Display::Flex)
                                .gap(8.0)
                                .child(stop_all(StopAllProps::new(agents()).size(StopAllSize::Sm)))
                                .child(stop_all(StopAllProps::new(Vec::new())))
                                .child(stop_all(StopAllProps::new(Vec::new()).size(StopAllSize::Sm))),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open the confirm, stop, read the receipt.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "stop-all-trigger")?;
    s.frame("confirm")?;
    click_named(s, "stop-all-confirm")?;
    s.frame("receipt")?;
    Ok(())
}
