//! Audio level preview.
use crate::gallery::{example, page_frame};
use crate::voice::{AudioLevelFrame, AudioLevelOptions, AudioLevelSource, audio_level_meter};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Audio level",
            "",
            [example(
                "Preview",
                audio_level_meter(
                    gui::value::Value::Fixed(AudioLevelSource {
                        active: true,
                        error: None,
                        frames: vec![AudioLevelFrame {
                            seconds: 0.0,
                            dbfs: -21.0,
                            spectrum: vec![(180.0, -23.0)],
                        }],
                    }),
                    AudioLevelOptions::default(),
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
