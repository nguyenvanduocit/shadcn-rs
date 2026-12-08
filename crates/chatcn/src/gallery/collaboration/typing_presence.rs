//! Typing presence gallery.

use super::{agent, conversation, person};
use crate::collaboration::{TypingPresenceProps, TypingPresenceTyper, typing_presence};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let stream = conversation();
            let footer = typing_presence(move || {
                TypingPresenceProps::default()
                    .fallback("Enter to send".to_owned())
                    .typers(if stream.status() == crate::StreamStatus::Ready {
                        Vec::new()
                    } else {
                        vec![
                            TypingPresenceTyper {
                                member: person(),
                                activity: None,
                            },
                            TypingPresenceTyper {
                                member: agent(),
                                activity: Some("checking the payout".into()),
                            },
                        ]
                    })
                    .linger(std::time::Duration::from_millis(400))
            });
            [
                example("Composer footer", footer),
                example(
                    "No typers",
                    typing_presence(TypingPresenceProps::default().fallback("Shift Enter for a new line".to_owned())),
                ),
            ]
        };
        page_frame("Typing presence", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(std::time::Duration::from_millis(350));
    s.frame("writing")?;
    s.wait(std::time::Duration::from_secs(2));
    s.frame("rest")?;
    Ok(())
}
