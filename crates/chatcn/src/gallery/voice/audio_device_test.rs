//! Audio device test gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{AudioDeviceTestProps, SpeakerCheck, ToneRequest, audio_device_test};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Audio device test",
        "",
        [
            example(
                "Audio device test",
                audio_device_test(
                    AudioDeviceTestProps::default()
                        .input_level(0.42)
                        .on_test_tone(|request: ToneRequest| request.finish(true))
                        .on_continue(|()| {}),
                ),
            ),
            example(
                "Clipping",
                audio_device_test(AudioDeviceTestProps::default().input_level(1.0)),
            ),
            example(
                "Speaker not heard",
                audio_device_test(
                    AudioDeviceTestProps::default().speaker_check(gui::Bind::default_value(SpeakerCheck::No)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "audio-device-test-tone")?;
    s.frame("check-speakers")?;
    crate::gallery::click_named(s, "audio-device-test-yes")?;
    s.frame("passed")?;
    Ok(())
}
