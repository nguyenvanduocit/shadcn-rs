//! Reporting a made up citation, the sentence shown in context; a custom trigger and a send that fails.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{ReportDialogProps, ReportReceipt, report_dialog};

const RESPONSE: &str = "Cold brew keeps for up to 14 days in the fridge. A 2019 study from the University of Lisbon \
                        found that caffeine content doubles after the first week, so a smaller cup goes further later on.";

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Report dialog",
            "Report a response with categories, the excerpt selected and an optional note.",
            [
                example(
                    "A made up citation",
                    div()
                        .max_width(Length::Px(560.0))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(text(RESPONSE).text_size(14.0))
                        .child(report_dialog(
                            ReportDialogProps::new(RESPONSE)
                                .selection(Some(
                                    "A 2019 study from the University of Lisbon found that caffeine content doubles \
                                     after the first week"
                                        .to_owned(),
                                ))
                                .on_submit(|_, reply| reply.done(ReportReceipt::new("RPT-4821"))),
                        )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Custom trigger, whole response",
                            report_dialog(ReportDialogProps::new(RESPONSE))
                                .trigger(button(ButtonVariant::Outline, ButtonSize::Sm).child("Report response")),
                        ))
                        .child(labelled(
                            "Send fails",
                            report_dialog(ReportDialogProps::new(RESPONSE).on_submit(|_, reply| {
                                reply.failed("You're offline. Your report is kept; send it again.")
                            }))
                            .trigger(button(ButtonVariant::Outline, ButtonSize::Sm).child("Report, offline")),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open the report.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "report-dialog-trigger")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("open")?;
    Ok(())
}
