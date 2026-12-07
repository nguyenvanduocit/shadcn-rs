//! Waveform preview.
use crate::gallery::{example, page_frame};
use crate::voice::{WaveformProps, waveform};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Waveform",
            "",
            [example(
                "Preview",
                waveform(
                    WaveformProps::default()
                        .peaks(vec![0.2, 0.6, 0.8, 0.15, 0.4, 0.6, 0.9, 0.35, 0.2])
                        .progress(0.43),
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
