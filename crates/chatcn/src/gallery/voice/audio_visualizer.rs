//! Audio visualizer preview.
use crate::gallery::{example, page_frame};
use crate::voice::{AudioVisualizerProps, AudioVisualizerVariant, audio_visualizer};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Audio visualizer",
            "",
            [example(
                "Preview",
                audio_visualizer(
                    AudioVisualizerProps::default()
                        .variant(AudioVisualizerVariant::Radial)
                        .bands(vec![0.2, 0.4, 0.8, 0.7, 0.1]),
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
