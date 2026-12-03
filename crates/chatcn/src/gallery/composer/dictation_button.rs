//! Dictation button: a simulated session in a composer (permission, live levels, transcribing, the transcript lands
//! in the text), then every state side by side.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{
    DictationButtonProps, DictationError, DictationState, PromptInputProps, dictation_button, prompt_input,
    prompt_input_submit, use_prompt_input,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// A recognizer played on gui's clock: asks, listens with a moving level, transcribes, then hands the text over.
#[derive(Clone, Copy)]
struct Session {
    status: Signal<DictationState>,
    level: Signal<f32>,
    heard: Signal<Option<String>>,
}

impl Session {
    fn new() -> Self {
        Self {
            status: Signal::new(DictationState::Idle),
            level: Signal::new(0.0),
            heard: Signal::new(None),
        }
    }

    fn start(self) {
        self.status.set(DictationState::Requesting);
        let _ = gui::clock::after(Duration::from_millis(600), move || {
            if self.status.get_untracked() == DictationState::Requesting {
                self.status.set(DictationState::Listening);
                self.wobble(0);
            }
        });
    }

    /// The level, as speech moves it, every 100 ms while listening.
    fn wobble(self, k: u32) {
        if !self.status.is_alive() || self.status.get_untracked() != DictationState::Listening {
            return;
        }
        let shape = [0.3, 0.8, 0.55, 0.95, 0.4, 0.7, 0.2, 0.85];
        let at = usize::try_from(k).unwrap_or(0).checked_rem(shape.len()).unwrap_or(0);
        self.level.set(shape.get(at).copied().unwrap_or(0.5));
        let _ = gui::clock::after(Duration::from_millis(100), move || self.wobble(k.wrapping_add(1)));
    }

    fn stop(self) {
        match self.status.get_untracked() {
            DictationState::Requesting => self.status.set(DictationState::Idle),
            DictationState::Listening => {
                self.status.set(DictationState::Transcribing);
                let _ = gui::clock::after(Duration::from_millis(800), move || {
                    self.heard.set(Some("Move the standup to Thursday at ten".to_owned()));
                    self.status.set(DictationState::Idle);
                });
            }
            DictationState::Idle | DictationState::Transcribing | DictationState::Error => {}
        }
    }
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let session = Session::new();
        let composer = div().width(520.0).child(
            prompt_input(PromptInputProps::default())
                .actions(move || {
                    // The transcript lands in the composer's text.
                    if let Some(h) = use_prompt_input() {
                        gui::watch(
                            move || session.heard.get(),
                            move |t, _| {
                                if let Some(t) = t {
                                    let now = gui::untrack(|| h.text());
                                    h.set_text(if now.trim().is_empty() { t.clone() } else { format!("{now} {t}") });
                                }
                            },
                        );
                    }
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(dictation_button(
                            DictationButtonProps::default()
                                .status(move || session.status.get())
                                .level(move || session.level.get())
                                .on_start(move || session.start())
                                .on_stop(move || session.stop()),
                        ))
                        .child(prompt_input_submit())
                }),
        );
        let state = |label: &'static str, props: DictationButtonProps| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .gap(8.0)
                .child(dictation_button(props))
                .child(text(label).text_size(12.0).text_color(move || c.get().fg_subtle))
        };
        let states = div()
            .display(Display::Flex)
            .align_items(Align::End)
            .gap(28.0)
            .padding_top(150.0)
            .child(state("Idle", DictationButtonProps::default()))
            .child(state("Requesting", DictationButtonProps::default().status(DictationState::Requesting)))
            .child(state(
                "Listening",
                DictationButtonProps::default().status(DictationState::Listening).level(0.8),
            ))
            .child(state("Transcribing", DictationButtonProps::default().status(DictationState::Transcribing)))
            .child(state(
                "Blocked",
                DictationButtonProps::default()
                    .status(DictationState::Error)
                    .error(Some(DictationError::NotAllowed)),
            ));
        page_frame(
            "Dictation button",
            "A microphone button: permission, live level bars, transcribing, and a blocked state that says how to fix it.",
            [example("Dictation", composer), example("States", states)],
        )
    })
    .into_element()
}

/// The session: asking, listening, transcribing, the text landed.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("states")?;
    crate::gallery::click_named(s, "dictation-button")?;
    s.frame("requesting")?;
    s.wait(Duration::from_millis(900));
    s.frame("listening")?;
    crate::gallery::click_named(s, "dictation-button")?;
    s.frame("transcribing")?;
    s.wait(Duration::from_millis(900));
    s.frame("landed")?;
    Ok(())
}
