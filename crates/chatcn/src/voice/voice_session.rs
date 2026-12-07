//! A voice or text session over application-provided conversation state.
use super::parts::live;
use super::{
    audio_visualizer::{AudioVisualizerProps, AudioVisualizerState, AudioVisualizerVariant, audio_visualizer},
    transcript::{TranscriptProps, TranscriptSegment, timestamp, transcript},
    voice_controls::{VoiceControlsProps, VoiceControlsStatus, toggle, voice_controls},
    voice_orb::{VoiceOrbProps, VoiceOrbState, voice_orb},
};
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text, text_bound};
use gui::{Live, NamedKey, TextField};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceSessionState {
    /// Idle.
    #[default]
    Idle,
    /// Connecting.
    Connecting,
    /// Listening.
    Listening,
    /// Thinking.
    Thinking,
    /// Speaking.
    Speaking,
    /// Interrupted.
    Interrupted,
    /// Muted.
    Muted,
    /// Reconnecting.
    Reconnecting,
    /// Error.
    Error,
    /// Ended.
    Ended,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceSessionMode {
    /// Voice.
    #[default]
    Voice,
    /// Text.
    Text,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceSessionProps {
    /// State.
    pub state: Value<VoiceSessionState>,
    /// Segments.
    pub segments: Value<Vec<TranscriptSegment>>,
    /// Input level.
    pub input_level: Value<f32>,
    /// Output level.
    pub output_level: Value<f32>,
    /// Visual.
    pub visual: Value<Option<AudioVisualizerVariant>>,
    /// Mode.
    pub mode: Bind<VoiceSessionMode>,
    /// Captions.
    pub captions: Bind<bool>,
    /// Muted.
    pub muted: Value<bool>,
    /// On muted change.
    pub on_muted_change: Option<Callback<bool>>,
    /// On send text.
    pub on_send_text: Option<Callback<String>>,
    /// On interrupt.
    pub on_interrupt: Option<Callback<()>>,
    /// On start.
    pub on_start: Option<Callback<()>>,
    /// On end.
    pub on_end: Option<Callback<()>>,
    /// On reconnect.
    pub on_reconnect: Option<Callback<()>>,
    /// Started at.
    pub started_at: Value<Option<u64>>,
    /// Ended at.
    pub ended_at: Value<Option<u64>>,
    /// Title.
    pub title: Value<String>,
    /// User label.
    pub user_label: Value<String>,
    /// Error message.
    pub error_message: Value<String>,
    /// Controls.
    pub controls: VoiceControlsProps,
    /// Placeholder.
    pub placeholder: Value<String>,
}

impl Default for VoiceSessionProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceSessionState::Idle),
            segments: Value::Fixed(Vec::new()),
            input_level: Value::Fixed(0.0),
            output_level: Value::Fixed(0.0),
            visual: Value::Fixed(None),
            mode: Bind::default(),
            captions: Bind::default_value(true),
            muted: Value::Fixed(false),
            on_muted_change: None,
            on_send_text: None,
            on_interrupt: None,
            on_start: None,
            on_end: None,
            on_reconnect: None,
            started_at: Value::Fixed(None),
            ended_at: Value::Fixed(None),
            title: Value::Fixed("Assistant".to_owned()),
            user_label: Value::Fixed("You".to_owned()),
            error_message: Value::Fixed("Check your connection and try again.".to_owned()),
            controls: VoiceControlsProps::default(),
            placeholder: Value::Fixed("Type a message".to_owned()),
        }
    }
}

impl VoiceSessionProps {
    setters!(mode: Bind<VoiceSessionMode>, captions: Bind<bool>, controls: VoiceControlsProps);
    /// Bind state to a value or getter.
    pub fn state<M>(mut self, value: impl IntoValue<VoiceSessionState, M>) -> Self {
        self.state = value.into_value();
        self
    }

    /// Bind segments to a value or getter.
    pub fn segments<M>(mut self, value: impl IntoValue<Vec<TranscriptSegment>, M>) -> Self {
        self.segments = value.into_value();
        self
    }

    /// Bind input level to a value or getter.
    pub fn input_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Bind output level to a value or getter.
    pub fn output_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.output_level = value.into_value();
        self
    }

    /// Bind visual to a value or getter.
    pub fn visual<M>(mut self, value: impl IntoValue<Option<AudioVisualizerVariant>, M>) -> Self {
        self.visual = value.into_value();
        self
    }

    /// Bind muted to a value or getter.
    pub fn muted<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.muted = value.into_value();
        self
    }

    /// Register the muted change handler.
    pub fn on_muted_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_muted_change = Some(Callback::from(f));
        self
    }

    /// Register the send text handler.
    pub fn on_send_text(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send_text = Some(Callback::from(f));
        self
    }

    /// Register the interrupt handler.
    pub fn on_interrupt(mut self, f: impl Fn() + 'static) -> Self {
        self.on_interrupt = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the start handler.
    pub fn on_start(mut self, f: impl Fn() + 'static) -> Self {
        self.on_start = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the end handler.
    pub fn on_end(mut self, f: impl Fn() + 'static) -> Self {
        self.on_end = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the reconnect handler.
    pub fn on_reconnect(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reconnect = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind started at to a value or getter.
    pub fn started_at<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.started_at = value.into_value();
        self
    }

    /// Bind ended at to a value or getter.
    pub fn ended_at<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.ended_at = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind user label to a value or getter.
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
        self
    }

    /// Bind error message to a value or getter.
    pub fn error_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_message = value.into_value();
        self
    }

    /// Bind placeholder to a value or getter.
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }
}

impl VoiceSessionProps {
    /// Initial mode when locally controlled.
    pub fn default_mode(mut self, v: VoiceSessionMode) -> Self {
        self.mode = self.mode.with_default(v);
        self
    }
    /// Report mode changes.
    pub fn on_mode_change(mut self, f: impl Into<Callback<VoiceSessionMode>>) -> Self {
        self.mode = self.mode.on_change(f);
        self
    }
    /// Initial captions setting.
    pub fn default_captions(mut self, v: bool) -> Self {
        self.captions = self.captions.with_default(v);
        self
    }
    /// Report captions changes.
    pub fn on_captions_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.captions = self.captions.on_change(f);
        self
    }
}

impl VoiceSessionState {
    fn orb(self) -> VoiceOrbState {
        match self {
            Self::Idle | Self::Ended => VoiceOrbState::Idle,
            Self::Connecting | Self::Reconnecting => VoiceOrbState::Connecting,
            Self::Listening => VoiceOrbState::Listening,
            Self::Thinking => VoiceOrbState::Thinking,
            Self::Speaking => VoiceOrbState::Speaking,
            Self::Interrupted => VoiceOrbState::Interrupted,
            Self::Muted => VoiceOrbState::Muted,
            Self::Error => VoiceOrbState::Error,
        }
    }
}
fn action(name: &'static str, label: &'static str, f: Option<Callback<()>>) -> Element {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(text(label))
        .on_click(move |_| {
            if let Some(f) = &f {
                f.call(());
            }
        })
        .into_element()
}

/// Mount a session surface with a persistent voice/text mode and an optional transcript.
pub fn voice_session(p: VoiceSessionProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let mode = use_model(p.mode.clone());
        let captions = use_model(p.captions.clone());
        let field = TextField::new("");
        let (title, label, visual, interrupt, status, footer, draft, turns) = (
            p.title.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.state.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let send = move || {
            if field.edit.with_untracked(|edit| edit.preedit().is_some()) {
                return false;
            }
            let value = field.text();
            if value.trim().is_empty() {
                return false;
            }
            if let Some(f) = &draft.on_send_text
                && f.call(value).is_some()
            {
                field.set_text("");
                return true;
            }
            false
        };
        let send_key = send.clone();
        let words = match p.on_muted_change.clone() {
            Some(f) => p.controls.clone().on_muted_change(move |v| {
                f.call(v);
            }),
            None => p.controls.clone(),
        };
        div()
            .named("voice-session")
            .width(440.0)
            .min_height(480.0)
            .padding(16.0)
            .gap(12.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .radius(move || c.get().radius.xxl)
            .background(move || Some(c.get().card))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::ArrowLeft) {
                            mode.set(VoiceSessionMode::Voice);
                            true
                        } else if ev.is(NamedKey::ArrowRight) {
                            mode.set(VoiceSessionMode::Text);
                            true
                        } else {
                            false
                        }
                    })
                    .child(text_bound(move || read(&title)).font_weight(600).flex_grow(1.0))
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("voice-session-voice")
                            .aria_checked(move || toggle(mode.get() == Some(VoiceSessionMode::Voice)))
                            .child(text("Voice"))
                            .on_click(move |_| mode.set(VoiceSessionMode::Voice)),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("voice-session-text")
                            .aria_checked(move || toggle(mode.get() == Some(VoiceSessionMode::Text)))
                            .child(text("Text"))
                            .on_click(move |_| mode.set(VoiceSessionMode::Text)),
                    ),
            )
            .child(show(
                move || mode.get() != Some(VoiceSessionMode::Text),
                move || {
                    let (v, i, l) = (visual.clone(), interrupt.clone(), label.clone());
                    let kind = v.visual.clone();
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(dynamic_view(
                            move || read(&kind),
                            move |kind| {
                                let a = v.clone();
                                let b = v.clone();
                                let s = v.state.clone();
                                if let Some(variant) = *kind {
                                    audio_visualizer(
                                        AudioVisualizerProps::default()
                                            .variant(variant)
                                            .state(move || match read(&s).orb() {
                                                VoiceOrbState::Listening => AudioVisualizerState::Listening,
                                                VoiceOrbState::Speaking => AudioVisualizerState::Speaking,
                                                VoiceOrbState::Connecting => AudioVisualizerState::Connecting,
                                                VoiceOrbState::Thinking => AudioVisualizerState::Thinking,
                                                _ => AudioVisualizerState::Idle,
                                            })
                                            .level(move || {
                                                if read(&a.state) == VoiceSessionState::Listening {
                                                    read(&a.input_level)
                                                } else {
                                                    read(&a.output_level)
                                                }
                                            }),
                                    )
                                    .into_element()
                                } else {
                                    voice_orb(
                                        VoiceOrbProps::default()
                                            .state(move || read(&s).orb())
                                            .input_level(move || Some(read(&a.input_level)))
                                            .output_level(move || Some(read(&b.output_level))),
                                    )
                                    .into_element()
                                }
                            },
                        ))
                        .child(show(
                            {
                                let s = i.state.clone();
                                let enabled = i.on_interrupt.is_some();
                                move || enabled && read(&s) == VoiceSessionState::Speaking
                            },
                            move || action("voice-session-interrupt", "Interrupt", i.on_interrupt.clone()),
                        ))
                        .child(div().aria_live(Live::Polite).child(text_bound(move || {
                            let state = read(&l.state);
                            match state {
                                VoiceSessionState::Reconnecting => "Reconnecting".into(),
                                VoiceSessionState::Ended => match (read(&l.started_at), read(&l.ended_at)) {
                                    (Some(start), Some(end)) => {
                                        format!("Call ended · {}", timestamp(end.saturating_sub(start)))
                                    }
                                    _ => "Call ended".into(),
                                },
                                _ => state.orb().label().into(),
                            }
                        })))
                },
            ))
            .child(show(
                move || mode.get() == Some(VoiceSessionMode::Text) || captions.get().unwrap_or(true),
                move || {
                    transcript(TranscriptProps {
                        segments: turns.segments.clone(),
                        user_label: turns.user_label.clone(),
                        assistant_label: turns.title.clone(),
                        ..TranscriptProps::default()
                    })
                },
            ))
            .child(show(
                move || mode.get() == Some(VoiceSessionMode::Text),
                move || {
                    let send = send.clone();
                    let send_key = send_key.clone();
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(
                            shadcn::textarea()
                                .field(field)
                                .placeholder(live(&p.placeholder))
                                .named("voice-session-composer")
                                .map(move |e| {
                                    let send = send_key.clone();
                                    e.on_key_down(move |ev| ev.is(NamedKey::Enter) && !ev.modifiers.shift && send())
                                }),
                        )
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("voice-session-send")
                                .child(text("Send"))
                                .on_click(move |_| {
                                    send();
                                }),
                        )
                },
            ))
            .child(dynamic_view(
                move || match read(&status) {
                    VoiceSessionState::Idle => 0,
                    VoiceSessionState::Ended => 1,
                    VoiceSessionState::Error => 2,
                    _ => 3,
                },
                move |view| match view {
                    0 => action("voice-session-start", "Start talking", footer.on_start.clone()),
                    1 => action("voice-session-start", "Start a new call", footer.on_start.clone()),
                    2 => {
                        let e = footer.error_message.clone();
                        div()
                            .child(text_bound(move || read(&e)))
                            .child(action("voice-session-close", "Close", footer.on_end.clone()))
                            .child(action(
                                "voice-session-reconnect",
                                "Reconnect",
                                footer.on_reconnect.clone(),
                            ))
                            .into_element()
                    }
                    _ => {
                        let s = footer.state.clone();
                        let mut controls = VoiceControlsProps {
                            input_level: footer.input_level.clone(),
                            muted: footer.muted.clone(),
                            ..words.clone()
                        }
                        .captions(move || captions.get().unwrap_or(true))
                        .on_captions_change(move |on| captions.set(on))
                        .status(move || {
                            if read(&s) == VoiceSessionState::Connecting {
                                VoiceControlsStatus::Connecting
                            } else {
                                VoiceControlsStatus::Active
                            }
                        });
                        if footer.on_end.is_some() {
                            controls.on_end = footer.on_end.clone();
                        }
                        voice_controls(controls)
                    }
                },
            ))
    })
    .into_element()
}
