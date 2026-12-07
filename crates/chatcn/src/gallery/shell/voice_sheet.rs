//! Voice sheet gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{VoiceSheetProps, VoiceSheetSegment, VoiceSheetState, voice_sheet};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the voice sheet example.
pub fn render() -> Element {
    page_frame(
        "Voice sheet",
        "Expand a voice call to read its transcript.",
        [example(
            "Voice sheet",
            voice_sheet(
                VoiceSheetProps::default()
                    .default_open(true)
                    .state(VoiceSheetState::Speaking)
                    .elapsed(82)
                    .segments(vec![VoiceSheetSegment {
                        id: "reply".into(),
                        speaker: "Assistant".into(),
                        text: "Your package has cleared customs.".into(),
                    }]),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "voice-sheet-grabber")?;
    s.frame("interaction")?;
    Ok(())
}
