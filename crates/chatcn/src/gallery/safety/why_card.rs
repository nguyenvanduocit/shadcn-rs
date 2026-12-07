//! Two actions from a reply, each with its reasons a click away, and the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{WhyCardProps, WhyEvidence, WhyInstruction, WhyRule, WhySize, WhyVariant, why_card};

fn reply() -> WhyCardProps {
    WhyCardProps::new("Drafted the reply and left it unsent for you to check.")
        .instruction(Some(WhyInstruction::new(
            "Answer the landlord about the boiler visit, but check with me before anything goes out.",
            Some("You, Monday 09:12".to_owned()),
        )))
        .evidence(vec![
            WhyEvidence::new("Email from Halden Lettings", Some("Mail".to_owned())).detail(Some(
                "Asks to confirm a boiler service on Thursday 6 November, 8 to 10 am.".to_owned(),
            )),
            WhyEvidence::new("Thursday 6 November", Some("Calendar".to_owned()))
                .detail(Some("Free until 11:30, then the dentist on Cole Street.".to_owned())),
        ])
        .rule(Some(
            WhyRule::new(
                "Ask before sending email to anyone outside your contacts.",
                Some("mail.send.external".to_owned()),
            )
            .source(Some("Workspace rule".to_owned())),
        ))
}

fn line(words: &'static str, props: WhyCardProps) -> gui::Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .height(44.0)
        .border_top(1.0)
        .child(text(words).text_size(13.0))
        .child(why_card(props))
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Why card",
            "Why the agent did that: the instruction, the evidence and the rule, a click from the action.",
            [
                example(
                    "Two actions",
                    div()
                        .max_width(Length::Px(580.0))
                        .child(line("Drafted a reply, not sent", reply()).named("why-demo-first"))
                        .child(line(
                            "Blocked 7:30 to 10:00 on Thursday",
                            WhyCardProps::new("Blocked 7:30 to 10:00 on Thursday.").evidence(vec![WhyEvidence::new(
                                "Email from Halden Lettings",
                                Some("Mail".to_owned()),
                            )]),
                        )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Inline, open",
                            why_card(reply().variant(WhyVariant::Inline)).default_open(true),
                        ))
                        .child(labelled(
                            "Small trigger and loading",
                            why_card(reply().size(WhySize::Sm).variant(WhyVariant::Inline).loading(true))
                                .default_open(true),
                        ))
                        .child(labelled(
                            "Nothing recorded",
                            why_card(WhyCardProps::new("Archived the thread.").variant(WhyVariant::Inline))
                                .default_open(true),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open the first action's reasons.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "why-card-trigger")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("open")?;
    Ok(())
}
