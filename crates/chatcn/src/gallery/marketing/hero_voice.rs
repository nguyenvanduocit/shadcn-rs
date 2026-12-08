//! Hero voice gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroVoiceProps, HeroVoiceTurn, hero_voice};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero voice",
        "Play and interrupt a front desk call.",
        [
            example(
                "Demo",
                hero_voice(
                    HeroVoiceProps::default()
                        .title("Give callers an answer.".to_owned())
                        .autoplay(false)
                        .script(vec![HeroVoiceTurn {
                            agent: true,
                            text: "Good morning. How can I help?".to_owned(),
                            duration: 800,
                            barge_in: Some("Go ahead.".to_owned()),
                        }]),
                ),
            ),
            example(
                "Centered, tap to start",
                hero_voice(
                    HeroVoiceProps::default()
                        .title("Talk to the front desk.".to_owned())
                        .centered(true)
                        .autoplay(false)
                        .sound(false)
                        .mic(false)
                        .script(vec![HeroVoiceTurn {
                            text: "I can check that reservation.".to_owned(),
                            agent: true,
                            duration: 1200,
                            barge_in: None,
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "hero-voice-orb")?;

    s.frame("playing")?;
    Ok(())
}
