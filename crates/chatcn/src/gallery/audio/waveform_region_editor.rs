//! Waveform region editor example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioStatus, WaveRegion, WaveformRegionEditorProps, waveform_region_editor};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    waveform_region_editor(
        WaveformRegionEditorProps::default()
            .duration(30.0)
            .peaks(vec![0.5, 0.9, 0.3, 0.8])
            .region(gui::Bind::default_value(Some(WaveRegion { start: 6.0, end: 10.0 }))),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Waveform region editor",
        "Select a region and compare its replacement.",
        [
            example("Waveform region editor", preview()),
            example(
                "Regeneration failure",
                waveform_region_editor(
                    WaveformRegionEditorProps::default()
                        .duration(24.0)
                        .peaks(vec![0.2, 0.5, 0.3])
                        .region(gui::Bind::default_value(Some(WaveRegion { start: 2.0, end: 6.0 })))
                        .status(AudioStatus::Error)
                        .error(Some("Could not generate a new region.".into())),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
