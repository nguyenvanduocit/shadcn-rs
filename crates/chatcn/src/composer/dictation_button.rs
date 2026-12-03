//! Dictation button: the composer's microphone. Idle it offers to dictate; while the microphone permission is asked it
//! can cancel; listening it fills with the ink and its level bars move with the voice; transcribing it spins and
//! waits; on an error a hint opens beside it with a title, how to fix it, Dismiss and Try again, without taking focus
//! from the composer.
//!
//! gui reads no microphone, so the button takes plain input from the app's recognizer: the state, a level from 0 to
//! 1, and the error. Its name follows the state (Dictate, Cancel dictation, Stop dictation, Transcribing, Dictate
//! again), `aria-pressed` while listening; a polite live region says "Waiting for microphone permission",
//! "Listening", "Transcribing". States crossfade in one footprint; the bars scale with a 100 ms linear transition,
//! each with its own weight and jitter, and hold still at half height under reduced motion.

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Element, Role, Signal, Toggled, div, icon, text};

use super::files::call;
use super::glyphs;
use super::picker_parts::announcer;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where dictation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DictationState {
    /// Ready to dictate.
    #[default]
    Idle,
    /// Asking for the microphone.
    Requesting,
    /// Hearing speech.
    Listening,
    /// Turning speech into text.
    Transcribing,
    /// Stopped by an error (see the error).
    Error,
}

/// Why dictation stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DictationError {
    /// The microphone permission was refused.
    NotAllowed,
    /// No microphone could be opened.
    AudioCapture,
    /// Nothing was heard.
    NoSpeech,
    /// The recognizer is offline.
    Network,
    /// This device cannot dictate.
    Unsupported,
    /// Something else.
    Unknown,
}

impl DictationError {
    /// The hint's title and how to fix it.
    #[must_use]
    pub const fn hint(self) -> (&'static str, &'static str) {
        match self {
            Self::NotAllowed => (
                "Microphone blocked",
                "Allow microphone access for this app in your system settings, then try again.",
            ),
            Self::AudioCapture => (
                "No microphone found",
                "Connect a microphone or close the app that is using it.",
            ),
            Self::NoSpeech => (
                "Didn\u{2019}t catch that",
                "Nothing was heard. Check the microphone and speak a little closer.",
            ),
            Self::Network => (
                "Connection lost",
                "Dictation needs a connection. Check it, then try again.",
            ),
            Self::Unsupported => (
                "Dictation unavailable",
                "This device can\u{2019}t turn speech into text. Type your message instead.",
            ),
            Self::Unknown => ("Dictation stopped", "Something went wrong. Try again."),
        }
    }
}

/// The button's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DictationSize {
    /// 28 px.
    Sm,
    /// 32 px.
    #[default]
    Md,
}

/// What the dictation button shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct DictationButtonProps {
    /// The state (a value or a closure).
    pub status: Value<DictationState>,
    /// The level, 0 to 1, while listening (a value or a closure).
    pub level: Value<f32>,
    /// Why it stopped, in the error state (a value or a closure).
    pub error: Value<Option<DictationError>>,
    /// A fix hint in place of the error's own.
    pub error_message: Option<String>,
    /// 28 or 32 px.
    pub size: DictationSize,
    /// Called to start (idle, or Try again after an error).
    pub on_start: Option<Callback<()>>,
    /// Called to stop listening; it also cancels a pending permission prompt.
    pub on_stop: Option<Callback<()>>,
}

impl Default for DictationButtonProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(DictationState::Idle),
            level: Value::Fixed(0.0),
            error: Value::Fixed(None),
            error_message: None,
            size: DictationSize::default(),
            on_start: None,
            on_stop: None,
        }
    }
}

impl DictationButtonProps {
    setters!(error_message: Option<String>, size: DictationSize);

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<DictationState, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`level`](Self::level): a value or a closure.
    #[must_use]
    pub fn level<M>(mut self, level: impl IntoValue<f32, M>) -> Self {
        self.level = level.into_value();
        self
    }

    /// Set [`error`](Self::error): a value or a closure.
    #[must_use]
    pub fn error<M>(mut self, error: impl IntoValue<Option<DictationError>, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// Set [`on_start`](Self::on_start).
    #[must_use]
    pub fn on_start(mut self, f: impl Fn() + 'static) -> Self {
        self.on_start = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
}

/// Each bar's weight: the middle ones move most.
const WEIGHTS: [f32; 4] = [0.7, 1.0, 0.9, 0.6];

/// A dictation button.
#[must_use]
pub fn dictation_button(props: DictationButtonProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let DictationButtonProps {
            status,
            level,
            error,
            error_message,
            size,
            on_start,
            on_stop,
        } = props;
        let state = gui::Computed::new(move || crate::read(&status));
        let side = if size == DictationSize::Sm { 28.0 } else { 32.0 };
        // Dismissed hints stay closed until the state changes.
        let dismissed = Signal::new(false);
        gui::watch(move || state.get(), move |_, _| dismissed.set(false));
        // Each bar's jitter, drawn again with each level.
        let jitter = Signal::new([1.0_f32; 4]);
        {
            let level = level.clone();
            gui::watch(
                move || crate::read(&level).to_bits(),
                move |_, _| {
                    let draw =
                        || 0.8 + 0.4 * f32::from(u16::try_from(gui::random::below(1000)).unwrap_or(500)) / 1000.0;
                    jitter.set([draw(), draw(), draw(), draw()]);
                },
            );
        }
        let i = Interaction::new();
        let (start, stop) = (on_start.clone(), on_stop);
        let press = move || match gui::untrack(|| state.get()) {
            DictationState::Idle | DictationState::Error => call(start.as_ref(), ()),
            DictationState::Requesting | DictationState::Listening => call(stop.as_ref(), ()),
            DictationState::Transcribing => {}
        };
        let unsupported = {
            let error = error.clone();
            move || state.get() == DictationState::Error && crate::read(&error) == Some(DictationError::Unsupported)
        };
        let off = unsupported;
        let button = div()
            .named("dictation-button")
            .interaction(i)
            .focusable()
            .role(Role::Button)
            .aria_label(move || {
                Some(
                    match state.get() {
                        DictationState::Idle => "Dictate",
                        DictationState::Requesting => "Cancel dictation",
                        DictationState::Listening => "Stop dictation",
                        DictationState::Transcribing => "Transcribing",
                        DictationState::Error => "Dictate again",
                    }
                    .to_owned(),
                )
            })
            .aria_pressed(move || {
                Some(if state.get() == DictationState::Listening {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .unavailable(move || state.get() == DictationState::Transcribing || off())
            .position(Position::Relative)
            .size(side)
            .flex_shrink(0.0)
            .hit_slop((44.0 - side) / 2.0)
            .radius(move || c.get().radius.md)
            .icon_size(16.0)
            .cursor(Cursor::Pointer)
            .text_color(move || {
                let t = c.get();
                match state.get() {
                    DictationState::Listening => t.primary_fg,
                    DictationState::Error => t.status.red.fg,
                    DictationState::Requesting => t.fg_subtle,
                    DictationState::Idle | DictationState::Transcribing => {
                        if i.hovered() {
                            t.fg
                        } else {
                            t.fg_muted
                        }
                    }
                }
            })
            .background(move || {
                let t = c.get();
                if state.get() == DictationState::Listening {
                    Some(t.primary)
                } else {
                    i.hovered().then_some(t.fill_hover)
                }
            })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| press())
            .child(dynamic_view(
                move || state.get(),
                move |s| face(c, *s, level.clone(), jitter).into_element(),
            ));
        let button = motion::pressable(button, i, motion::PRESS_SCALE);
        let hint_error = error;
        // Keyed on the error's kind: a caller that changes the error while the hint shows gets its hint.
        let hint = dynamic_view(
            move || {
                (state.get() == DictationState::Error && !dismissed.get())
                    .then(|| crate::read(&hint_error).unwrap_or(DictationError::Unknown))
            },
            move |kind| match kind {
                Some(kind) => hint(c, *kind, error_message.clone(), dismissed, on_start.clone()).into_element(),
                None => div().into_element(),
            },
        );
        div()
            .named("dictation")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_shrink(0.0)
            .child(button)
            .child(hint)
            .child(announcer("dictation-said", move || {
                match state.get() {
                    DictationState::Requesting => "Waiting for microphone permission",
                    DictationState::Listening => "Listening",
                    DictationState::Transcribing => "Transcribing",
                    DictationState::Idle | DictationState::Error => "",
                }
                .to_owned()
            }))
    })
    .into_element()
}

/// The face of `state`: a layer over the whole button, so the old one fades out under it (150 ms swap).
fn face(c: ChatcnHandle, state: DictationState, level: Value<f32>, jitter: Signal<[f32; 4]>) -> Div {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .animation(motion::swap_in(0.9))
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)));
    match state {
        DictationState::Idle => layer.named("dictation-mic").child(icon(glyphs::mic())),
        DictationState::Requesting => layer
            .named("dictation-requesting")
            .child(icon(glyphs::mic()).animation(motion::blink())),
        DictationState::Transcribing => layer.named("dictation-spinner").child(shadcn::spinner().size(16.0)),
        DictationState::Error => layer.named("dictation-blocked").child(icon(glyphs::mic_off())),
        DictationState::Listening => WEIGHTS.iter().enumerate().fold(
            layer.named("dictation-level").aria_hidden(true).gap(2.0),
            |d, (k, w)| {
                let level = level.clone();
                let w = *w;
                d.child(
                    div()
                        .named("dictation-bar")
                        .width(2.0)
                        .height(move || {
                            if motion::reduced() {
                                return 7.0;
                            }
                            let j = jitter.with(|j| j.get(k).copied().unwrap_or(1.0));
                            14.0 * (0.2 + crate::read(&level).clamp(0.0, 1.0) * w * j).clamp(0.2, 1.0)
                        })
                        .radius(1.0)
                        .background(move || c.get().primary_fg)
                        .transition(Properties::HEIGHT)
                        .duration_ms(100.0)
                        .ease(Easing::Linear),
                )
            },
        ),
    }
}

/// The error hint above the button: title, fix, Dismiss and Try again (none when dictation is unsupported).
fn hint(
    c: ChatcnHandle,
    kind: DictationError,
    message: Option<String>,
    dismissed: Signal<bool>,
    on_start: Option<Callback<()>>,
) -> Div {
    let (title, fix) = kind.hint();
    let fix = message.unwrap_or_else(|| fix.to_owned());
    let retry = kind != DictationError::Unsupported;
    let button = |name: &'static str, label: &'static str, primary: bool, f: Box<dyn Fn()>| {
        let i = Interaction::new();
        div()
            .named(name)
            .interaction(i)
            .focusable()
            .role(Role::Button)
            .height(28.0)
            .padding_x(10.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || c.get().radius.sm)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .text_color(move || if primary { c.get().primary_fg } else { c.get().fg_muted })
            .background(move || {
                let t = c.get();
                if primary {
                    Some(if i.hovered() { t.primary_hover } else { t.primary })
                } else {
                    i.hovered().then_some(t.fill_hover)
                }
            })
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| f())
            .child(text(label))
    };
    crate::primitives::popup_surface(div())
        .named("dictation-hint")
        .role(Role::Group)
        .aria_label(title.to_owned())
        .position(Position::Absolute)
        .bottom(Length::Calc { fraction: 1.0, px: 8.0 })
        .left(-8.0)
        .width(290.0)
        .padding(12.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .text_size(13.0)
        .animation(motion::enter(motion::POPOVER))
        .exit_animation(motion::exit(motion::exit_of(motion::POPOVER)))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(14.0)
                .child(
                    div()
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(glyphs::mic_off())),
                )
                .child(text(title).font_weight(500)),
        )
        .child(
            text(fix)
                .named("dictation-hint-fix")
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::End)
                .gap(4.0)
                .child(button(
                    "dictation-dismiss",
                    "Dismiss",
                    false,
                    Box::new(move || dismissed.set(true)),
                ))
                .when(retry, |d| {
                    d.child(button(
                        "dictation-retry",
                        "Try again",
                        true,
                        Box::new(move || call(on_start.as_ref(), ())),
                    ))
                }),
        )
}
