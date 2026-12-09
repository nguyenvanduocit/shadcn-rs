//! Gallery for presence fan.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PresenceFanPerson, PresenceFanProps, presence_fan};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("presence-fan")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Presence fan",
            "",
            [example(
                "Presence fan",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        presence_fan(PresenceFanProps::default().shown(3).people(vec![
                            PresenceFanPerson::new("a", "Ines Duarte", "ID"),
                            PresenceFanPerson::new("b", "Kofi Mensah", "KM"),
                            PresenceFanPerson::new("c", "Mei Tanaka", "MT"),
                            PresenceFanPerson::new("d", "Arjun Rao", "AR"),
                            PresenceFanPerson::new("e", "Aoife Byrne", "AB"),
                        ]))
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
