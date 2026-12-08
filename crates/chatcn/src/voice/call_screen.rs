//! Call screen.

use super::live_captions::{hint, panel, status_text, voice_action};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// State shown on the call screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallScreenStatus {
    /// An incoming call is waiting to be answered.
    #[default]
    Incoming,
    /// An outgoing call is connecting.
    Calling,
    /// The call is connected.
    Active,
    /// The call is on hold.
    OnHold,
    /// The connection is being re-established.
    Reconnecting,
    /// The call has ended.
    Ended,
    /// The call failed.
    Failed,
}

pub(super) fn call_action(
    name: &'static str,
    label: &'static str,
    visible: impl Fn() -> bool + Copy + 'static,
    callback: Option<gui::Callback<()>>,
    guard: crate::evals::scores_parts::OnePress,
) -> impl IntoElement {
    gui::component::show(visible, move || {
        let cb = callback.clone();
        let enabled = cb.is_some();
        voice_action(
            name,
            move || label.to_owned(),
            move || enabled && visible() && !guard.held(),
            move || {
                if let Some(cb) = &cb
                    && guard.take()
                {
                    cb.call(());
                }
            },
        )
    })
}

fn toggle_button(model: gui::UseModel<bool>, name: &'static str, label: &'static str) -> shadcn::Button {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .aria_checked(move || super::voice_controls::toggle(model.get().unwrap_or_default()))
        .on_click(move |_| model.set(!model.get_untracked().unwrap_or_default()))
        .child(gui::text(label))
}

/// Builds an application-supplied call control.
pub fn call_screen_control(label: impl Into<String>, action: impl Fn() + 'static) -> shadcn::Button {
    let label = label.into();
    voice_action("call-screen-control", move || label.clone(), || true, action)
}

/// Inputs and callbacks for call screen.
#[derive(Clone)]
#[non_exhaustive]
pub struct CallScreenProps {
    name: Value<String>,
    detail: Value<String>,
    avatar: Option<Element>,
    status: Value<CallScreenStatus>,
    started_at: Value<Option<u64>>,
    ended_at: Value<Option<u64>>,
    output_level: Value<f32>,
    muted: gui::Bind<bool>,
    speaker: gui::Bind<bool>,
    keypad: gui::Bind<bool>,
    on_digit: Option<gui::Callback<String>>,
    tones: Value<bool>,
    on_tone: Option<gui::Callback<String>>,
    on_accept: Option<gui::Callback<()>>,
    on_decline: Option<gui::Callback<()>>,
    on_hang_up: Option<gui::Callback<()>>,
    on_redial: Option<gui::Callback<()>>,
    error_message: Value<String>,
    actions: Option<Element>,
}

impl Default for CallScreenProps {
    fn default() -> Self {
        Self {
            name: Value::Fixed("Support".to_owned()),
            detail: Value::Fixed("".to_owned()),
            avatar: None,
            status: Value::Fixed(CallScreenStatus::Incoming),
            started_at: Value::Fixed(None),
            ended_at: Value::Fixed(None),
            output_level: Value::Fixed(0.0),
            muted: gui::Bind::default_value(false),
            speaker: gui::Bind::default_value(false),
            keypad: gui::Bind::default_value(false),
            on_digit: None,
            tones: Value::Fixed(true),
            on_tone: None,
            on_accept: None,
            on_decline: None,
            on_hang_up: None,
            on_redial: None,
            error_message: Value::Fixed("The call failed. Try dialing again.".to_owned()),
            actions: None,
        }
    }
}

impl CallScreenProps {
    /// Initial muted value when the component owns it.
    #[must_use]
    pub fn default_muted(mut self, value: bool) -> Self {
        self.muted = self.muted.with_default(value);
        self
    }

    /// Reports a change to muted.
    #[must_use]
    pub fn on_muted_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.muted = self.muted.on_change(callback);
        self
    }

    /// Initial speaker value when the component owns it.
    #[must_use]
    pub fn default_speaker(mut self, value: bool) -> Self {
        self.speaker = self.speaker.with_default(value);
        self
    }

    /// Reports a change to speaker.
    #[must_use]
    pub fn on_speaker_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.speaker = self.speaker.on_change(callback);
        self
    }

    /// Initial keypad value when the component owns it.
    #[must_use]
    pub fn default_keypad(mut self, value: bool) -> Self {
        self.keypad = self.keypad.with_default(value);
        self
    }

    /// Reports a change to keypad.
    #[must_use]
    pub fn on_keypad_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.keypad = self.keypad.on_change(callback);
        self
    }

    /// Sets name.
    #[must_use]
    pub fn name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.name = value.into_value();
        self
    }

    /// Sets detail.
    #[must_use]
    pub fn detail<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.detail = value.into_value();
        self
    }

    /// Sets avatar.
    #[must_use]
    pub fn avatar(mut self, value: Option<Element>) -> Self {
        self.avatar = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<CallScreenStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets started at.
    #[must_use]
    pub fn started_at<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.started_at = value.into_value();
        self
    }

    /// Sets ended at.
    #[must_use]
    pub fn ended_at<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.ended_at = value.into_value();
        self
    }

    /// Sets output level.
    #[must_use]
    pub fn output_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.output_level = value.into_value();
        self
    }

    /// Sets muted.
    #[must_use]
    pub fn muted(mut self, value: gui::Bind<bool>) -> Self {
        self.muted = value;
        self
    }

    /// Sets speaker.
    #[must_use]
    pub fn speaker(mut self, value: gui::Bind<bool>) -> Self {
        self.speaker = value;
        self
    }

    /// Sets keypad.
    #[must_use]
    pub fn keypad(mut self, value: gui::Bind<bool>) -> Self {
        self.keypad = value;
        self
    }

    /// Sets on digit.
    #[must_use]
    pub fn on_digit(mut self, value: impl Into<gui::Callback<String>>) -> Self {
        self.on_digit = Some(value.into());
        self
    }

    /// Sets tones.
    #[must_use]
    pub fn tones<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.tones = value.into_value();
        self
    }

    /// Sets on tone.
    #[must_use]
    pub fn on_tone(mut self, value: impl Into<gui::Callback<String>>) -> Self {
        self.on_tone = Some(value.into());
        self
    }

    /// Sets on accept.
    #[must_use]
    pub fn on_accept(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_accept = Some(value.into());
        self
    }

    /// Sets on decline.
    #[must_use]
    pub fn on_decline(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_decline = Some(value.into());
        self
    }

    /// Sets on hang up.
    #[must_use]
    pub fn on_hang_up(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_hang_up = Some(value.into());
        self
    }

    /// Sets on redial.
    #[must_use]
    pub fn on_redial(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_redial = Some(value.into());
        self
    }

    /// Sets error message.
    #[must_use]
    pub fn error_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_message = value.into_value();
        self
    }

    /// Sets actions.
    #[must_use]
    pub fn actions(mut self, value: Option<Element>) -> Self {
        self.actions = value;
        self
    }
}

/// Mounts call screen.
#[must_use]
pub fn call_screen(props: CallScreenProps) -> Element {
    gui::once::component(move || {
        let name = gui::Computed::new(super::parts::live(&props.name));
        let detail = gui::Computed::new(super::parts::live(&props.detail));
        let avatar = props.avatar;
        let status = gui::Computed::new(super::parts::live(&props.status));
        let started_at = gui::Computed::new(super::parts::live(&props.started_at));
        let ended_at = gui::Computed::new(super::parts::live(&props.ended_at));
        let output_level = gui::Computed::new(super::parts::live(&props.output_level));
        let muted = props.muted;
        let speaker = props.speaker;
        let keypad = props.keypad;
        let on_digit = props.on_digit;
        let tones = gui::Computed::new(super::parts::live(&props.tones));
        let on_tone = props.on_tone;
        let on_accept = props.on_accept;
        let on_decline = props.on_decline;
        let on_hang_up = props.on_hang_up;
        let on_redial = props.on_redial;
        let error_message = gui::Computed::new(super::parts::live(&props.error_message));
        let actions = props.actions;
        let clock = super::voice_widget::call_clock(started_at, ended_at);
        let muted = gui::once::use_model(muted);
        let speaker = gui::once::use_model(speaker);
        let keypad = gui::once::use_model(keypad);
        let digits = gui::Signal::new(String::new());
        let guard = crate::evals::scores_parts::OnePress::new(move || status.get());
        let active = move || matches!(status.get(), CallScreenStatus::Active | CallScreenStatus::OnHold);
        let pad = move || active() && keypad.get().unwrap_or_default();
        let send = std::rc::Rc::new(move |digit: char| {
            if !pad() {
                return;
            }
            digits.update(|digits| digits.push(digit));
            if let Some(f) = &on_digit {
                f.call(digit.to_string());
            }
            if tones.get()
                && let Some(tone) = &on_tone
            {
                tone.call(digit.to_string());
            }
        });
        let send_key = send.clone();
        let theme = crate::theme::use_chatcn();
        let picture = avatar.unwrap_or_else(|| {
            gui::text_bound(move || {
                name.get()
                    .split_whitespace()
                    .filter_map(|part| part.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase()
            })
            .into_element()
        });
        panel("call-screen")
            .max_width(380.0)
            .align_items(Align::Center)
            .on_key_down(move |event| {
                if !pad() || event.modifiers.alt || event.modifiers.command || event.modifiers.control {
                    return false;
                }
                if event.is(gui::NamedKey::Escape) {
                    keypad.set(false);
                    return true;
                }
                if event.is(gui::NamedKey::Backspace) {
                    digits.update(|digits| {
                        digits.pop();
                    });
                    return true;
                }
                if let gui::Key::Character(ch) = &event.key
                    && let Some(digit) = ch
                        .chars()
                        .next()
                        .filter(|digit| digit.is_ascii_digit() || matches!(*digit, '*' | '#'))
                {
                    if !event.repeat {
                        send_key(digit);
                    }
                    return true;
                }
                false
            })
            .child(
                gui::div()
                    .size(72.0)
                    .radius(999.0)
                    .display(Display::Flex)
                    .justify_content(Justify::Center)
                    .align_items(Align::Center)
                    .border(2.0)
                    .border_color(move || {
                        theme.get().accent.opacity(if crate::motion::reduced() {
                            0.55
                        } else {
                            super::waveform::unit(output_level.get()).mul_add(0.8, 0.2)
                        })
                    })
                    .background(move || theme.get().fill)
                    .child(picture),
            )
            .child(gui::text_bound(move || name.get()).font_weight(600).text_size(20.0))
            .child(hint(move || detail.get()))
            .child(status_text(move || match status.get() {
                CallScreenStatus::Incoming => "Incoming call".to_owned(),
                CallScreenStatus::Calling => "Calling".to_owned(),
                CallScreenStatus::Active => "Call connected".to_owned(),
                CallScreenStatus::OnHold => "On hold".to_owned(),
                CallScreenStatus::Reconnecting => "Reconnecting".to_owned(),
                CallScreenStatus::Ended => "Call ended".to_owned(),
                CallScreenStatus::Failed => error_message.get(),
            }))
            .child(hint(clock).role(gui::Role::Timer))
            .child(gui::component::show(active, move || {
                crate::observability::parts::row(6.0)
                    .child(super::voice_widget::mute_button(muted, "call-screen-mute"))
                    .child(toggle_button(speaker, "call-screen-speaker", "Speaker"))
                    .child(toggle_button(keypad, "call-screen-keypad", "Keypad"))
            }))
            .child(gui::component::show(pad, move || {
                let send = send.clone();
                let grid = gui::div()
                    .display(Display::Grid)
                    .grid_columns(vec![Track::Fr(1.0); 3])
                    .gap(6.0);
                crate::observability::parts::col(8.0)
                    .child(status_text(move || digits.get()).named("call-screen-digits"))
                    .child("123456789*0#".chars().fold(grid, move |grid, digit| {
                        let send = send.clone();
                        grid.child(voice_action(
                            "call-screen-digit",
                            move || digit.to_string(),
                            pad,
                            move || send(digit),
                        ))
                    }))
            }))
            .child(actions)
            .child(call_action(
                "call-screen-accept",
                "Accept",
                move || status.get() == CallScreenStatus::Incoming,
                on_accept,
                guard,
            ))
            .child(call_action(
                "call-screen-decline",
                "Decline",
                move || status.get() == CallScreenStatus::Incoming,
                on_decline,
                guard,
            ))
            .child(call_action(
                "call-screen-hang-up",
                "Hang up",
                move || {
                    matches!(
                        status.get(),
                        CallScreenStatus::Calling
                            | CallScreenStatus::Active
                            | CallScreenStatus::OnHold
                            | CallScreenStatus::Reconnecting
                    )
                },
                on_hang_up,
                guard,
            ))
            .child(call_action(
                "call-screen-redial",
                "Redial",
                move || matches!(status.get(), CallScreenStatus::Ended | CallScreenStatus::Failed),
                on_redial,
                guard,
            ))
    })
    .into_element()
}
