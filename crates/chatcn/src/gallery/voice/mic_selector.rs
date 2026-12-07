//! Mic selector preview.
use crate::gallery::{example, page_frame};
use crate::voice::{AudioDevice, MicPermission, MicSelectorProps, mic_selector};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Mic selector",
            "",
            [example(
                "Preview",
                mic_selector(
                    MicSelectorProps::default()
                        .permission(MicPermission::Granted)
                        .devices(vec![AudioDevice {
                            device_id: "desk".into(),
                            label: "Desk microphone".into(),
                        }])
                        .default_value("desk"),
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
