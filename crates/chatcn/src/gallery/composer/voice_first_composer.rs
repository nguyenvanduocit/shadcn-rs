//! Voice first composer: a cook with floury hands talks to a recipe assistant (a recognizer played on gui's clock),
//! then every state side by side.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{
    DictationError, PromptInputProps, SendStatus, VoiceFirstComposerProps, VoiceMode, voice_first_composer,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// What the cook says, word by word.
const SAID: &[&str] = &[
    "I've", "got", "two", "chicken", "thighs,", "half", "a", "bag", "of", "spinach", "and", "some", "feta.", "What",
    "can", "I", "make", "in", "twenty", "minutes?",
];

/// A recognizer on gui's clock: while the mic is open a word arrives every 250 ms, held as interim until the next
/// three settle it; the level moves with speech.
#[derive(Clone, Copy)]
struct Recognizer {
    heard: Signal<String>,
    interim: Signal<String>,
    listening: Signal<bool>,
    level: Signal<f32>,
    next: Signal<usize>,
}

impl Recognizer {
    fn new() -> Self {
        Self {
            heard: Signal::new(String::new()),
            interim: Signal::new(String::new()),
            listening: Signal::new(false),
            level: Signal::new(0.0),
            next: Signal::new(0),
        }
    }

    /// The mic opened: hear the next word in 250 ms.
    fn start(self) {
        let _ = gui::clock::after(Duration::from_millis(250), move || self.word());
    }

    fn word(self) {
        if !self.listening.is_alive() || !self.listening.get_untracked() {
            return;
        }
        let k = self.next.get_untracked();
        let Some(w) = SAID.get(k) else {
            self.listening.set(false);
            return;
        };
        self.next.set(k.saturating_add(1));
        let shape = [0.35, 0.8, 0.55, 0.95, 0.4, 0.7];
        self.level.set(
            shape
                .get(k.checked_rem(shape.len()).unwrap_or(0))
                .copied()
                .unwrap_or(0.5),
        );
        self.interim.update(|i| {
            if !i.is_empty() {
                i.push(' ');
            }
            i.push_str(w);
        });
        // Every third word the interim ones settle.
        if k % 3 == 2 {
            self.settle();
        }
        let _ = gui::clock::after(Duration::from_millis(250), move || self.word());
    }

    /// The interim words become final.
    fn settle(self) {
        let interim = self.interim.get_untracked();
        if interim.is_empty() {
            return;
        }
        self.heard.update(|h| {
            if !h.is_empty() {
                h.push(' ');
            }
            h.push_str(&interim);
        });
        self.interim.set(String::new());
    }

    /// Start over.
    fn replay(self) {
        self.listening.set(false);
        self.heard.set(String::new());
        self.interim.set(String::new());
        self.next.set(0);
        self.listening.set(true);
        self.start();
    }
}

const WORDS: &str = "Move my dentist appointment to Thursday afternoon and tell Rafaela I\u{2019}ll be late";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let r = Recognizer::new();
        let demo = div()
            .width(640.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(
                text("Hands covered in flour. Talk first, type when it is easier.")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted),
            )
            .child(
                voice_first_composer(
                    VoiceFirstComposerProps::default()
                        .interim(move || r.interim.get())
                        .level(move || r.level.get()),
                )
                .model(r.heard)
                .listening(r.listening)
                .on_listening_change(move |open: bool| {
                    if open {
                        r.start();
                    } else {
                        r.settle();
                    }
                }),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .child(
                        text("Type takes every word said so far, even the unsettled ones.")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                            .named("voice-first-replay")
                            .child(text("Replay"))
                            .on_click(move |_| r.replay()),
                    ),
            );
        let w = || div().width(640.0);
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(state(
                "Ready, nothing said yet",
                w().child(voice_first_composer(VoiceFirstComposerProps::default())),
            ))
            .child(state(
                "Listening, the last words still settling",
                w().child(
                    voice_first_composer(VoiceFirstComposerProps::default().interim("afternoon and").level(0.7))
                        .default_value("Move my dentist appointment to Thursday")
                        .default_listening(true),
                ),
            ))
            .child(state(
                "Finishing the transcript",
                w().child(
                    voice_first_composer(VoiceFirstComposerProps::default().processing(true)).default_value(WORDS),
                ),
            ))
            .child(state(
                "Words in, ready to send or add more",
                w().child(voice_first_composer(VoiceFirstComposerProps::default()).default_value(WORDS)),
            ))
            .child(state(
                "Switched to typing, the words kept",
                w().child(
                    voice_first_composer(VoiceFirstComposerProps::default())
                        .default_value(format!("{WORDS}, around 20 minutes"))
                        .default_mode(VoiceMode::Text),
                ),
            ))
            .child(state(
                "A reply streaming, Stop in the send button",
                w().child(voice_first_composer(
                    VoiceFirstComposerProps::default().input(PromptInputProps::default().status(SendStatus::Streaming)),
                )),
            ))
            .child(state(
                "Microphone blocked",
                w().child(voice_first_composer(
                    VoiceFirstComposerProps::default().error(Some(DictationError::NotAllowed)),
                )),
            ))
            .child(state(
                "Disabled",
                w().child(
                    voice_first_composer(
                        VoiceFirstComposerProps::default().input(PromptInputProps::default().disabled(true)),
                    )
                    .default_value(WORDS),
                ),
            ));
        page_frame(
            "Voice first composer",
            "Talking comes first: a large mic that becomes the live waveform, the words as they are said, and one \
             tap to switch to typing without losing any of them.",
            [example("Voice first composer", demo), example("States", states)],
        )
    })
    .into_element()
}

/// A captioned state.
fn state(caption: &'static str, body: Div) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            text(caption)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(body)
}

/// Talk, hear words arrive, switch to typing.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "voice-first-mic")?;
    s.wait(Duration::from_millis(1600));
    s.frame("listening")?;
    crate::gallery::click_named(s, "voice-first-type")?;
    s.frame("typing")?;
    crate::gallery::click_named(s, "voice-first-talk")?;
    s.wait(Duration::from_millis(600));
    s.frame("talking again")?;
    Ok(())
}
