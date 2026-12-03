//! Voice message: voice notes on both sides of a bakery chat, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div};

use super::stack;
use crate::conversation::{TranscriptStatus, VoiceMessageVariant, use_message_audio, voice_message};
use crate::gallery::{example, page_frame};

const VAN: &str = "Quick one: the delivery van is stuck on the bridge, so the bread will be about twenty minutes \
                   late. I will text when we are moving again.";
const FRIDAY: &str = "Friday at six works. I'll tell the morning team and keep the second oven free until eight.";

/// Loudness samples that look like speech: syllables with short gaps, made from `seed`.
fn speech(seed: u32, n: u32) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let x = i.wrapping_mul(2_654_435_761).wrapping_add(seed.wrapping_mul(40_503)) >> 20;
            let level = f32::from(u16::try_from(x % 1000).unwrap_or(0)) / 1000.0;
            if i % 17 == 9 { 0.05 } else { 0.35 + level * 0.65 }
        })
        .collect()
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(12.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let paused = use_message_audio(22.0);
        paused.seek(9.0);
        let chat = stack(24.0)
            .width(560.0)
            .child(
                voice_message(14.0)
                    .peaks(speech(1, 120))
                    .transcript(Some(VAN.to_owned()))
                    .unplayed(true),
            )
            .child(
                div().display(Display::Flex).justify_content(Justify::End).child(
                    voice_message(6.0)
                        .peaks(speech(2, 80))
                        .transcript(Some(FRIDAY.to_owned()))
                        .default_transcript_open(true),
                ),
            );
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(40.0)
            .child(labelled(
                "Not played yet",
                voice_message(11.0)
                    .peaks(speech(3, 90))
                    .transcript(Some(VAN.to_owned()))
                    .unplayed(true),
            ))
            .child(labelled(
                "Paused part way, transcript open",
                voice_message(22.0)
                    .audio(paused)
                    .peaks(speech(4, 160))
                    .transcript(Some(VAN.to_owned()))
                    .default_transcript_open(true),
            ))
            .child(labelled(
                "Transcribing",
                voice_message(8.0)
                    .peaks(speech(5, 60))
                    .variant(VoiceMessageVariant::Flat)
                    .transcript_status(TranscriptStatus::Transcribing),
            ))
            .child(labelled(
                "No transcript",
                voice_message(8.0)
                    .peaks(speech(6, 60))
                    .variant(VoiceMessageVariant::Flat),
            ))
            .child(labelled(
                "A long note",
                voice_message(754.0)
                    .peaks(speech(7, 2_000))
                    .transcript(Some(VAN.to_owned())),
            ))
            .child(labelled(
                "Could not load",
                voice_message(11.0).peaks(speech(8, 90)).error(Some(String::new())),
            ))
            .child(labelled(
                "Disabled",
                voice_message(11.0)
                    .peaks(speech(9, 90))
                    .transcript(Some(VAN.to_owned()))
                    .disabled(true),
            ));
        page_frame(
            "Voice message",
            "A voice note whose waveform is the seek bar, with speed, an unplayed dot and a transcript underneath.",
            [example("Bakery chat", chat), example("States", states)],
        )
    })
    .into_element()
}

/// The first note played for a second and a half, then its transcript opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "voice-message-play")?;
    s.wait(Duration::from_millis(1_500));
    s.frame("playing")?;
    crate::gallery::click_named(s, "voice-message-play")?;
    crate::gallery::click_named(s, "voice-message-transcript-toggle")?;
    s.wait(Duration::from_millis(250));
    s.frame("transcript")?;
    Ok(())
}
