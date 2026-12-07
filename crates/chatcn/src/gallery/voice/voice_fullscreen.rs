//! Voice full screen gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{VoiceFullscreenProps, VoiceSessionState, voice_fullscreen};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Voice full screen",
        "",
        [
            example(
                "Voice full screen",
                voice_fullscreen(
                    VoiceFullscreenProps::default()
                        .state(VoiceSessionState::Listening)
                        .on_end(|()| {}),
                ),
            ),
            example(
                "Screen share",
                voice_fullscreen(
                    VoiceFullscreenProps::default()
                        .screen_share(gui::Bind::default_value(true))
                        .screen_media(Some(gui::text("Project notes").into_element())),
                ),
            ),
            example(
                "Connection lost",
                voice_fullscreen(VoiceFullscreenProps::default().state(VoiceSessionState::Error)),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "voice-fullscreen-toggle-camera")?;
    s.frame("self-view")?;
    Ok(())
}
