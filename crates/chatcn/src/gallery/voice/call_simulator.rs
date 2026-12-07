//! Call simulator preview.
use crate::gallery::{example, page_frame};
use crate::voice::{CallPersona, CallSimulatorProps, SimCheck, SimCheckStatus, SimTurn, call_simulator};
use crate::{ChatcnStream, script as chat_script};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        let stream = ChatcnStream::play(chat_script().assistant().text("I can help with that booking.").build());
        page_frame(
            "Call simulator",
            "",
            [example(
                "Preview",
                call_simulator(
                    CallSimulatorProps::default()
                        .personas(vec![CallPersona {
                            id: "refund".into(),
                            label: "Refund request".into(),
                        }])
                        .checks(vec![SimCheck {
                            id: "policy".into(),
                            label: "Explains the refund policy".into(),
                            status: SimCheckStatus::Passed,
                            note: None,
                        }])
                        .transcript(move || {
                            stream
                                .messages()
                                .into_iter()
                                .map(|m| SimTurn {
                                    id: m.id.clone(),
                                    speaker: "Agent".into(),
                                    text: m.text(),
                                })
                                .collect::<Vec<_>>()
                        }),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
