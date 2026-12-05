//! Paying at checkout, the kinds of gate and their answered states.

use std::time::Duration;

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::labelled;
use crate::computer_use::{GateKind, GateStatus, SensitiveActionGateProps, sensitive_action_gate};
use crate::gallery::{example, page_frame};

fn pay() -> SensitiveActionGateProps {
    SensitiveActionGateProps::default()
        .title("Pay $124.60".to_owned())
        .target(Some("to Northtrail".to_owned()))
        .reason(Some(
            "To finish the order for the Ridge Runner 2 in size 10.5, under your $140 limit.".to_owned(),
        ))
        .url(Some("https://northtrail.example/checkout".to_owned()))
        .expected_host(Some("northtrail.example".to_owned()))
        .details(vec![
            ("Card".to_owned(), "Visa ending 4417".to_owned()),
            ("Ship to".to_owned(), "18 Linden Row, Portland".to_owned()),
            ("Arrives".to_owned(), "Thu, Nov 5".to_owned()),
        ])
        .consequence(Some("Charged right away. Returns are free for 30 days.".to_owned()))
}

/// The demo, the kinds and the states.
pub fn render() -> Element {
    component(|| {
        let status = Signal::new(GateStatus::Pending);
        let now = gui::clock::wall_time();
        let expires = now.checked_add(Duration::from_secs(235)).unwrap_or(now);
        let state = |s: GateStatus| {
            sensitive_action_gate(pay().status(s).error_text(Some("The card was declined.".to_owned())))
        };
        page_frame(
            "Sensitive action gate",
            "Confirm before the agent pays, sends, deletes or signs in, with the exact details.",
            [
                example(
                    "Paying at checkout",
                    div().max_width(Length::Px(460.0)).child(sensitive_action_gate(move || {
                        pay()
                            .status(status.get())
                            .expires_at(Some(expires))
                            .on_confirm(move || status.set(GateStatus::Approved))
                            .on_deny(move || status.set(GateStatus::Denied))
                    })),
                ),
                example(
                    "Kinds",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(labelled(
                            "Send, with the message",
                            sensitive_action_gate(
                                SensitiveActionGateProps::default()
                                    .kind(GateKind::Send)
                                    .title("Send the email".to_owned())
                                    .target(Some("to Priya Natarajan".to_owned()))
                                    .preview(Some(
                                        "Hi Priya, the receipt for the October shoes is attached.".to_owned(),
                                    )),
                            ),
                        ))
                        .child(labelled(
                            "Delete, with a hold",
                            sensitive_action_gate(
                                SensitiveActionGateProps::default()
                                    .kind(GateKind::Delete)
                                    .title("Delete 14 drafts".to_owned())
                                    .consequence(Some("Deleted drafts cannot be restored.".to_owned())),
                            ),
                        ))
                        .child(labelled(
                            "Sign in",
                            sensitive_action_gate(
                                SensitiveActionGateProps::default()
                                    .kind(GateKind::Login)
                                    .title("Sign in to Ledgerly".to_owned())
                                    .url(Some("https://app.ledgerly.example/login".to_owned()))
                                    .expected_host(Some("ledgerly.example".to_owned())),
                            ),
                        ))
                        .child(labelled(
                            "A lookalike site",
                            sensitive_action_gate(
                                SensitiveActionGateProps::default()
                                    .kind(GateKind::Login)
                                    .title("Sign in to Ledgerly".to_owned())
                                    .url(Some("https://ledgerly-secure.example.net/login".to_owned()))
                                    .expected_host(Some("ledgerly.example".to_owned())),
                            ),
                        )),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .max_width(Length::Px(460.0))
                        .child(state(GateStatus::Confirming))
                        .child(state(GateStatus::Approved))
                        .child(state(GateStatus::Denied))
                        .child(state(GateStatus::Expired))
                        .child(state(GateStatus::Error)),
                ),
            ],
        )
    })
    .into_element()
}

/// Let the countdown run a little.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_secs(3));
    s.frame("later")?;
    Ok(())
}
