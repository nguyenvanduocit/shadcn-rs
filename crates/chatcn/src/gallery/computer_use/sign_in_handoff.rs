//! Take over, sign in, hand back: the relay line follows control. And every step of the handoff.

use std::time::Duration;

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::labelled;
use crate::computer_use::{HandoffState, SignInHandoffProps, sign_in_handoff};
use crate::gallery::{click_named, example, page_frame};

fn props(state: HandoffState) -> SignInHandoffProps {
    SignInHandoffProps::default()
        .state(state)
        .site("Ledgerly".to_owned())
        .url(Some(
            "https://app.ledgerly.example/login?next=%2Fexpenses%2Fnew".to_owned(),
        ))
        .waiting_since(gui::clock::wall_time().checked_sub(Duration::from_secs(78)))
        .account(Some("ada@northfield.example".to_owned()))
        .next_step(Some("File the Northtrail receipt".to_owned()))
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let state = Signal::new(HandoffState::Needed);
        page_frame(
            "Sign in handoff",
            "The pause where you sign in and hand control back to the agent.",
            [
                example(
                    "Take over, sign in, hand back",
                    div().max_width(Length::Px(460.0)).child(sign_in_handoff(move || {
                        props(state.get())
                            .on_take_over(move || state.set(HandoffState::User))
                            .on_hand_back(move || state.set(HandoffState::Done))
                            .on_skip(move || state.set(HandoffState::Skipped))
                    })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(labelled("Needed", sign_in_handoff(props(HandoffState::Needed))))
                        .child(labelled("You sign in", sign_in_handoff(props(HandoffState::User))))
                        .child(labelled("Checking", sign_in_handoff(props(HandoffState::Checking))))
                        .child(labelled("Done", sign_in_handoff(props(HandoffState::Done))))
                        .child(labelled("Failed", sign_in_handoff(props(HandoffState::Failed))))
                        .child(labelled("Skipped", sign_in_handoff(props(HandoffState::Skipped)))),
                ),
            ],
        )
    })
    .into_element()
}

/// Take over, then hand back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "sign-in-handoff-primary")?;
    s.frame("you")?;
    click_named(s, "sign-in-handoff-primary")?;
    s.frame("handed back")?;
    Ok(())
}
