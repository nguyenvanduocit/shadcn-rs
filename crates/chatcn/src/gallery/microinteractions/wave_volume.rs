//! Gallery for wave volume.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{WaveVolumeProps, wave_volume};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("wave-volume")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Wave volume",
            "",
            [example(
                "Wave volume",
                show(
                    move || !stream.parts().is_empty(),
                    || wave_volume(WaveVolumeProps::default().default_value(0.65)),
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
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowLeft, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
