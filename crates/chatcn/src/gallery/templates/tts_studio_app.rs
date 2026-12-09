//! TTS Studio App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{SpeechProject, TemplateLayout, TtsStudioAppProps, tts_studio_app};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "TTS Studio App",
        "Produce paragraph takes, review alternatives, and budget spoken characters across scripts.",
        [example(
            "TTS Studio App",
            tts_studio_app(
                TtsStudioAppProps::default()
                    .projects(vec![
                        SpeechProject::default()
                            .id("intro".into())
                            .name("Museum audio guide".into())
                            .paragraphs(vec![crate::audio::StudioParagraph {
                                id: "welcome".into(),
                                voice_id: "narrator".into(),
                                text: "Welcome to the sculpture gallery.".into(),
                                ..Default::default()
                            }]),
                    ])
                    .voices(vec![crate::audio::SpeechVoice {
                        id: "narrator".into(),
                        name: "Narrator".into(),
                        ..Default::default()
                    }])
                    .characters(60)
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("script")?;
    click_named(s, "tts-app-change-voice")?;
    s.frame("library")?;
    Ok(())
}
