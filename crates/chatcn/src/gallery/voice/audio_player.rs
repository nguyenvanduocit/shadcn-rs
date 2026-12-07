//! Audio player preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{AudioPlayerProps, audio_player};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Audio player",
            "",
            [example(
                "Preview",
                audio_player(
                    AudioPlayerProps::default()
                        .title("Support call".to_owned())
                        .duration(74.0)
                        .current_time(15.0)
                        .peaks(vec![0.3, 0.6, 0.5, 0.4, 0.8, 0.4]),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "audio-player-play")?;
    s.frame("changed")?;
    Ok(())
}
