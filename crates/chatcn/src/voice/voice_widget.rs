//! Voice widget.

use super::live_captions::{LiveCaptionsProps, hint, live_captions, panel, status_text, voice_action};
use super::transcript::TranscriptSegment;
use super::voice_controls::ChatcnMicrophoneError;
use super::voice_orb::{VoiceOrbProps, VoiceOrbState, voice_orb};
use super::voice_session::VoiceSessionState;
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Content shown in the voice widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WidgetView {
    /// Show the call controls.
    #[default]
    Call,
    /// Show the transcript.
    Transcript,
}
/// Side on which the voice widget is placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceSide {
    /// Place the widget on the end side.
    #[default]
    End,
    /// Place the widget on the start side.
    Start,
}
/// How the voice widget is positioned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoicePosition {
    /// Keep the widget in its parent’s layout flow.
    #[default]
    Contained,
    /// Place the widget in an overlay that fills its parent.
    Fixed,
}

/// Function that builds a custom orb from voice orb properties.
pub type VoiceOrbFactory = std::rc::Rc<dyn Fn(VoiceOrbProps) -> Element>;

pub(super) fn placement(position: VoicePosition) -> gui::Positioning {
    match position {
        VoicePosition::Contained => gui::Positioning::InFlow,
        VoicePosition::Fixed => gui::Positioning::Fill,
    }
}

pub(super) fn letter(event: &gui::KeyEvent, want: &str) -> bool {
    !event.modifiers.alt
        && !event.modifiers.control
        && !event.modifiers.command
        && matches!(&event.key, gui::Key::Character(key) if key.eq_ignore_ascii_case(want))
}

pub(super) fn orb_state(state: VoiceSessionState) -> VoiceOrbState {
    match state {
        VoiceSessionState::Idle | VoiceSessionState::Ended => VoiceOrbState::Idle,
        VoiceSessionState::Connecting | VoiceSessionState::Reconnecting => VoiceOrbState::Connecting,
        VoiceSessionState::Listening => VoiceOrbState::Listening,
        VoiceSessionState::Thinking => VoiceOrbState::Thinking,
        VoiceSessionState::Speaking => VoiceOrbState::Speaking,
        VoiceSessionState::Interrupted => VoiceOrbState::Interrupted,
        VoiceSessionState::Muted => VoiceOrbState::Muted,
        VoiceSessionState::Error => VoiceOrbState::Error,
    }
}

pub(super) fn is_call_active(state: VoiceSessionState) -> bool {
    !matches!(
        state,
        VoiceSessionState::Idle | VoiceSessionState::Ended | VoiceSessionState::Error
    )
}

pub(super) fn state_label(state: VoiceSessionState, error: String) -> String {
    if state == VoiceSessionState::Error {
        error
    } else if state == VoiceSessionState::Ended {
        "Call ended".to_owned()
    } else if state == VoiceSessionState::Reconnecting {
        "Reconnecting".to_owned()
    } else {
        orb_state(state).label().to_owned()
    }
}

pub(super) fn call_clock(
    start: gui::Computed<Option<u64>>,
    end: gui::Computed<Option<u64>>,
) -> impl Fn() -> String + Copy + 'static {
    let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(1), move || {
        start.get().is_some() && end.get().is_none()
    });
    move || {
        let _sample = tick.get();
        start.get().map_or_else(String::new, |start| {
            let end = end.get().unwrap_or_else(|| {
                let duration = gui::clock::wall_time()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
            });
            super::transcript::timestamp(end.saturating_sub(start))
        })
    }
}

pub(super) fn mute_button(model: gui::UseModel<bool>, name: &'static str) -> shadcn::Button {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .aria_checked(move || super::voice_controls::toggle(model.get().unwrap_or_default()))
        .child(gui::text_bound(move || {
            if model.get().unwrap_or_default() {
                "Unmute"
            } else {
                "Mute"
            }
            .to_owned()
        }))
        .on_click(move |_| model.set(!model.get_untracked().unwrap_or_default()))
}

pub(super) fn call_orb(
    props: VoiceOrbProps,
    factory: Option<VoiceOrbFactory>,
    can_interrupt: bool,
    state: gui::Computed<VoiceSessionState>,
    interrupt: Option<gui::Callback<()>>,
) -> gui::Div {
    let orb = if let Some(factory) = factory {
        factory(props)
    } else {
        voice_orb(props)
    };
    let can = move || can_interrupt && state.get() == VoiceSessionState::Speaking;
    let press = crate::evals::scores_parts::OnePress::new(move || state.get());
    gui::div()
        .align_self(Align::Center)
        .child(orb)
        .child(gui::component::show(can, move || {
            let interrupt = interrupt.clone();
            voice_action(
                "voice-orb-interrupt",
                || "Interrupt".to_owned(),
                move || can() && !press.held(),
                move || {
                    if let Some(callback) = &interrupt
                        && press.take()
                    {
                        callback.call(());
                    }
                },
            )
        }))
}

/// Inputs and callbacks for voice widget.
#[derive(Clone)]
#[non_exhaustive]
pub struct VoiceWidgetProps {
    state: Value<VoiceSessionState>,
    segments: Value<Vec<TranscriptSegment>>,
    input_level: Value<f32>,
    output_level: Value<f32>,
    started_at: Value<Option<u64>>,
    ended_at: Value<Option<u64>>,
    agent_name: Value<String>,
    agent_detail: Value<String>,
    user_label: Value<String>,
    muted: gui::Bind<bool>,
    on_start: Option<gui::Callback<()>>,
    on_end: Option<gui::Callback<()>>,
    on_reconnect: Option<gui::Callback<()>>,
    on_interrupt: Option<gui::Callback<()>>,
    error_message: Value<String>,
    orb: Option<VoiceOrbFactory>,
    position: Value<VoicePosition>,
    launcher_label: Value<String>,
    open: gui::Bind<bool>,
    consent: Value<Option<String>>,
    privacy_href: Value<Option<String>>,
    on_privacy: Option<gui::Callback<String>>,
    consented: gui::Bind<bool>,
    view: gui::Bind<WidgetView>,
    on_send_transcript: Option<gui::Callback<()>>,
    mic_error: Value<Option<ChatcnMicrophoneError>>,
    on_retry_microphone: Option<gui::Callback<()>>,
    side: Value<VoiceSide>,
}

impl Default for VoiceWidgetProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceSessionState::Idle),
            segments: Value::Fixed(Vec::new()),
            input_level: Value::Fixed(0.0),
            output_level: Value::Fixed(0.0),
            started_at: Value::Fixed(None),
            ended_at: Value::Fixed(None),
            agent_name: Value::Fixed("Assistant".to_owned()),
            agent_detail: Value::Fixed("".to_owned()),
            user_label: Value::Fixed("You".to_owned()),
            muted: gui::Bind::default_value(false),
            on_start: None,
            on_end: None,
            on_reconnect: None,
            on_interrupt: None,
            error_message: Value::Fixed("The call was disconnected.".to_owned()),
            orb: None,
            position: Value::Fixed(VoicePosition::Fixed),
            launcher_label: Value::Fixed("Talk to us".to_owned()),
            open: gui::Bind::default_value(false),
            consent: Value::Fixed(Some("This call can be recorded and transcribed.".to_owned())),
            privacy_href: Value::Fixed(None),
            on_privacy: None,
            consented: gui::Bind::default_value(false),
            view: gui::Bind::default_value(WidgetView::Call),
            on_send_transcript: None,
            mic_error: Value::Fixed(None),
            on_retry_microphone: None,
            side: Value::Fixed(VoiceSide::End),
        }
    }
}

impl VoiceWidgetProps {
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

    /// Initial open value when the component owns it.
    #[must_use]
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = self.open.with_default(value);
        self
    }

    /// Reports a change to open.
    #[must_use]
    pub fn on_open_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(callback);
        self
    }

    /// Initial consented value when the component owns it.
    #[must_use]
    pub fn default_consented(mut self, value: bool) -> Self {
        self.consented = self.consented.with_default(value);
        self
    }

    /// Reports a change to consented.
    #[must_use]
    pub fn on_consented_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.consented = self.consented.on_change(callback);
        self
    }

    /// Initial view value when the component owns it.
    #[must_use]
    pub fn default_view(mut self, value: WidgetView) -> Self {
        self.view = self.view.with_default(value);
        self
    }

    /// Reports a change to view.
    #[must_use]
    pub fn on_view_change(mut self, callback: impl Into<gui::Callback<WidgetView>>) -> Self {
        self.view = self.view.on_change(callback);
        self
    }

    /// Sets state.
    #[must_use]
    pub fn state<M>(mut self, value: impl IntoValue<VoiceSessionState, M>) -> Self {
        self.state = value.into_value();
        self
    }

    /// Sets segments.
    #[must_use]
    pub fn segments<M>(mut self, value: impl IntoValue<Vec<TranscriptSegment>, M>) -> Self {
        self.segments = value.into_value();
        self
    }

    /// Sets input level.
    #[must_use]
    pub fn input_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Sets output level.
    #[must_use]
    pub fn output_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.output_level = value.into_value();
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

    /// Sets agent name.
    #[must_use]
    pub fn agent_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_name = value.into_value();
        self
    }

    /// Sets agent detail.
    #[must_use]
    pub fn agent_detail<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_detail = value.into_value();
        self
    }

    /// Sets user label.
    #[must_use]
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
        self
    }

    /// Sets muted.
    #[must_use]
    pub fn muted(mut self, value: gui::Bind<bool>) -> Self {
        self.muted = value;
        self
    }

    /// Sets on start.
    #[must_use]
    pub fn on_start(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_start = Some(value.into());
        self
    }

    /// Sets on end.
    #[must_use]
    pub fn on_end(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_end = Some(value.into());
        self
    }

    /// Sets on reconnect.
    #[must_use]
    pub fn on_reconnect(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_reconnect = Some(value.into());
        self
    }

    /// Sets on interrupt.
    #[must_use]
    pub fn on_interrupt(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_interrupt = Some(value.into());
        self
    }

    /// Sets error message.
    #[must_use]
    pub fn error_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_message = value.into_value();
        self
    }

    /// Sets orb.
    #[must_use]
    pub fn orb(mut self, value: Option<VoiceOrbFactory>) -> Self {
        self.orb = value;
        self
    }

    /// Sets position.
    #[must_use]
    pub fn position<M>(mut self, value: impl IntoValue<VoicePosition, M>) -> Self {
        self.position = value.into_value();
        self
    }

    /// Sets launcher label.
    #[must_use]
    pub fn launcher_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.launcher_label = value.into_value();
        self
    }

    /// Sets open.
    #[must_use]
    pub fn open(mut self, value: gui::Bind<bool>) -> Self {
        self.open = value;
        self
    }

    /// Sets consent.
    #[must_use]
    pub fn consent<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.consent = value.into_value();
        self
    }

    /// Sets privacy href.
    #[must_use]
    pub fn privacy_href<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.privacy_href = value.into_value();
        self
    }

    /// Sets on privacy.
    #[must_use]
    pub fn on_privacy(mut self, value: impl Into<gui::Callback<String>>) -> Self {
        self.on_privacy = Some(value.into());
        self
    }

    /// Sets consented.
    #[must_use]
    pub fn consented(mut self, value: gui::Bind<bool>) -> Self {
        self.consented = value;
        self
    }

    /// Sets view.
    #[must_use]
    pub fn view(mut self, value: gui::Bind<WidgetView>) -> Self {
        self.view = value;
        self
    }

    /// Sets on send transcript.
    #[must_use]
    pub fn on_send_transcript(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_send_transcript = Some(value.into());
        self
    }

    /// Sets mic error.
    #[must_use]
    pub fn mic_error<M>(mut self, value: impl IntoValue<Option<ChatcnMicrophoneError>, M>) -> Self {
        self.mic_error = value.into_value();
        self
    }

    /// Sets on retry microphone.
    #[must_use]
    pub fn on_retry_microphone(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_retry_microphone = Some(value.into());
        self
    }

    /// Sets side.
    #[must_use]
    pub fn side<M>(mut self, value: impl IntoValue<VoiceSide, M>) -> Self {
        self.side = value.into_value();
        self
    }
}

/// Mounts voice widget.
#[must_use]
pub fn voice_widget(props: VoiceWidgetProps) -> Element {
    gui::once::component(move || {
        let state = gui::Computed::new(super::parts::live(&props.state));
        let segments = gui::Computed::new(super::parts::live(&props.segments));
        let input_level = gui::Computed::new(super::parts::live(&props.input_level));
        let output_level = gui::Computed::new(super::parts::live(&props.output_level));
        let started_at = gui::Computed::new(super::parts::live(&props.started_at));
        let ended_at = gui::Computed::new(super::parts::live(&props.ended_at));
        let agent_name = gui::Computed::new(super::parts::live(&props.agent_name));
        let agent_detail = gui::Computed::new(super::parts::live(&props.agent_detail));
        let user_label = gui::Computed::new(super::parts::live(&props.user_label));
        let muted = props.muted;
        let on_start = props.on_start;
        let on_end = props.on_end;
        let on_reconnect = props.on_reconnect;
        let on_interrupt = props.on_interrupt;
        let error_message = gui::Computed::new(super::parts::live(&props.error_message));
        let orb = props.orb;
        let position = gui::Computed::new(super::parts::live(&props.position));
        let launcher_label = gui::Computed::new(super::parts::live(&props.launcher_label));
        let open = props.open;
        let consent = gui::Computed::new(super::parts::live(&props.consent));
        let privacy_href = gui::Computed::new(super::parts::live(&props.privacy_href));
        let on_privacy = props.on_privacy;
        let consented = props.consented;
        let view = props.view;
        let on_send_transcript = props.on_send_transcript;
        let mic_error = gui::Computed::new(super::parts::live(&props.mic_error));
        let on_retry_microphone = props.on_retry_microphone;
        let side = gui::Computed::new(super::parts::live(&props.side));
        let muted = gui::once::use_model(muted);
        let clock = call_clock(started_at, ended_at);
        let can_interrupt = on_interrupt.is_some();
        let can_start = on_start.is_some();
        let can_end = on_end.is_some();
        let can_reconnect = on_reconnect.is_some();
        let start = crate::evals::scores_parts::OnePress::new(move || state.get());
        let stop = crate::evals::scores_parts::OnePress::new(move || state.get());
        let mute = move || muted.set(!muted.get_untracked().unwrap_or_default());
        let levels = VoiceOrbProps::default()
            .state(move || orb_state(state.get()))
            .input_level(move || Some(input_level.get()))
            .output_level(move || Some(output_level.get()));

        let open = gui::once::use_model(open);
        let consented = gui::once::use_model(consented);
        let view = gui::once::use_model(view);
        let launcher = gui::FocusHandle::new();
        let show_panel = move || open.get().unwrap_or_default();
        let close = move || {
            open.set(false);
            launcher.focus();
        };
        let agreed = move || consent.get().is_none() || consented.get().unwrap_or_default();
        let has_email = on_send_transcript.is_some();
        let c = crate::theme::use_chatcn();
        let panel_view = gui::component::show(show_panel, move || {
            let levels = levels.clone();
            let orb = orb.clone();
            let interrupt = on_interrupt.clone();
            let on_start = on_start.clone();
            let on_reconnect = on_reconnect.clone();
            let on_end = on_end.clone();
            let on_send_transcript = on_send_transcript.clone();
            let on_privacy = on_privacy.clone();
            let on_retry_microphone = on_retry_microphone.clone();
            let first = gui::FocusHandle::new();
            let consent_focus = gui::FocusHandle::new();
            let start_focus = gui::FocusHandle::new();
            gui::on_mounted(move || {
                if !agreed() {
                    consent_focus.focus();
                } else if can_start && state.get() == VoiceSessionState::Idle {
                    start_focus.focus();
                } else {
                    first.focus();
                }
            });
            panel("voice-widget-panel")
                .role(gui::Role::Dialog)
                .aria_label(move || Some(agent_name.get()))
                .width(332.0)
                .animation(crate::motion::enter(0.22))
                .exit_animation(crate::motion::exit(0.16))
                .on_key_down(move |event| {
                    if event.is(gui::NamedKey::Escape) {
                        close();
                        true
                    } else if is_call_active(state.get()) && letter(event, "m") {
                        if !event.repeat {
                            mute();
                        }
                        true
                    } else {
                        false
                    }
                })
                .child(
                    crate::observability::parts::row(8.0)
                        .justify_content(Justify::Between)
                        .child(gui::text_bound(move || agent_name.get()).font_weight(600))
                        .child(
                            voice_action("voice-widget-minimize", || "Minimize".to_owned(), || true, close)
                                .track_focus(first),
                        ),
                )
                .child(gui::component::show(
                    move || !agreed(),
                    move || {
                        let on_privacy = on_privacy.clone();
                        crate::observability::parts::col(8.0)
                            .child(hint(move || consent.get().unwrap_or_default()))
                            .child(
                                voice_action(
                                    "voice-widget-consent",
                                    || "I agree".to_owned(),
                                    || true,
                                    move || consented.set(true),
                                )
                                .track_focus(consent_focus),
                            )
                            .child(gui::component::show(
                                move || privacy_href.get().is_some(),
                                move || {
                                    let callback = on_privacy.clone();
                                    let enabled = callback.is_some();
                                    voice_action(
                                        "voice-widget-privacy",
                                        || "Privacy policy".to_owned(),
                                        move || enabled,
                                        move || {
                                            if let (Some(url), Some(callback)) = (privacy_href.get(), &callback) {
                                                callback.call(url);
                                            }
                                        },
                                    )
                                },
                            ))
                    },
                ))
                .child(gui::component::show(agreed, move || {
                    let levels = levels.clone();
                    let orb = orb.clone();
                    let interrupt = interrupt.clone();
                    let on_start = on_start.clone();
                    let on_reconnect = on_reconnect.clone();
                    let on_end = on_end.clone();
                    let on_send_transcript = on_send_transcript.clone();
                    let on_retry_microphone = on_retry_microphone.clone();
                    crate::observability::parts::col(10.0)
                        .child(status_text(move || state_label(state.get(), error_message.get())))
                        .child(hint(clock))
                        .child(gui::component::show(
                            move || view.get().unwrap_or_default() == WidgetView::Call,
                            move || call_orb(levels.clone(), orb.clone(), can_interrupt, state, interrupt.clone()),
                        ))
                        .child(gui::component::show(
                            move || {
                                view.get().unwrap_or_default() == WidgetView::Call
                                    && state.get() == VoiceSessionState::Idle
                            },
                            move || hint(move || agent_detail.get()),
                        ))
                        .child(gui::component::show(
                            move || {
                                view.get().unwrap_or_default() == WidgetView::Call
                                    && segments.with(|all| !all.is_empty())
                            },
                            move || {
                                live_captions(
                                    LiveCaptionsProps::default()
                                        .segments(move || segments.get())
                                        .agent_label(move || agent_name.get())
                                        .user_label(move || user_label.get()),
                                )
                            },
                        ))
                        .child(gui::component::show(
                            move || view.get().unwrap_or_default() == WidgetView::Transcript,
                            move || {
                                super::transcript::transcript(
                                    super::transcript::TranscriptProps::default()
                                        .segments(move || segments.get())
                                        .user_label(move || user_label.get())
                                        .assistant_label(move || agent_name.get()),
                                )
                            },
                        ))
                        .child(voice_action(
                            "voice-widget-view",
                            move || {
                                if view.get().unwrap_or_default() == WidgetView::Call {
                                    "Show transcript"
                                } else {
                                    "Show call"
                                }
                                .to_owned()
                            },
                            || true,
                            move || {
                                view.set(if view.get_untracked().unwrap_or_default() == WidgetView::Call {
                                    WidgetView::Transcript
                                } else {
                                    WidgetView::Call
                                });
                            },
                        ))
                        .child(gui::component::show(
                            move || is_call_active(state.get()),
                            move || mute_button(muted, "voice-widget-mute"),
                        ))
                        .child(gui::component::show(
                            move || mic_error.get().is_some(),
                            move || {
                                let retry = on_retry_microphone.clone();
                                let enabled = retry.is_some();
                                crate::observability::parts::col(6.0)
                                    .child(
                                        gui::text_bound(move || {
                                            mic_error.get().map_or_else(String::new, |error| error.message)
                                        })
                                        .role(gui::Role::Alert),
                                    )
                                    .child(voice_action(
                                        "voice-widget-retry-mic",
                                        || "Try microphone again".to_owned(),
                                        move || enabled,
                                        move || {
                                            if let Some(callback) = &retry {
                                                callback.call(());
                                            }
                                        },
                                    ))
                            },
                        ))
                        .child(gui::component::show(
                            move || state.get() == VoiceSessionState::Idle,
                            move || {
                                let callback = on_start.clone();
                                voice_action(
                                    "voice-widget-start",
                                    || "Start call".to_owned(),
                                    move || can_start && !start.held(),
                                    move || {
                                        if let Some(callback) = &callback
                                            && start.take()
                                        {
                                            callback.call(());
                                        }
                                    },
                                )
                                .track_focus(start_focus)
                            },
                        ))
                        .child(gui::component::show(
                            move || matches!(state.get(), VoiceSessionState::Error | VoiceSessionState::Ended),
                            move || {
                                let callback = on_reconnect.clone();
                                voice_action(
                                    "voice-widget-reconnect",
                                    || "Reconnect".to_owned(),
                                    move || can_reconnect && !start.held(),
                                    move || {
                                        if let Some(callback) = &callback
                                            && start.take()
                                        {
                                            callback.call(());
                                        }
                                    },
                                )
                            },
                        ))
                        .child(gui::component::show(
                            move || is_call_active(state.get()),
                            move || {
                                let callback = on_end.clone();
                                voice_action(
                                    "voice-widget-end",
                                    || "End call".to_owned(),
                                    move || can_end && !stop.held(),
                                    move || {
                                        if let Some(callback) = &callback
                                            && stop.take()
                                        {
                                            callback.call(());
                                        }
                                    },
                                )
                            },
                        ))
                        .child(gui::component::show(
                            move || has_email && state.get() == VoiceSessionState::Ended,
                            move || {
                                let callback = on_send_transcript.clone();
                                voice_action(
                                    "voice-widget-email",
                                    || "Email transcript".to_owned(),
                                    || true,
                                    move || {
                                        if let Some(callback) = &callback {
                                            callback.call(());
                                        }
                                    },
                                )
                            },
                        ))
                }))
        });
        let body = crate::observability::parts::col(8.0)
            .named("voice-widget")
            .justify_content(move || {
                if position.get() == VoicePosition::Fixed {
                    Justify::End
                } else {
                    Justify::Start
                }
            })
            .padding(move || {
                if position.get() == VoicePosition::Fixed {
                    16.0
                } else {
                    0.0
                }
            })
            .pass_through()
            .position(Position::Relative)
            .align_items(move || {
                if side.get() == VoiceSide::Start {
                    Align::Start
                } else {
                    Align::End
                }
            })
            .child(panel_view)
            .child(
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                    .named("voice-widget-launcher")
                    .track_focus(launcher)
                    .aria_expanded(move || Some(show_panel()))
                    .border_color(move || c.get().border)
                    .on_click(move |_| {
                        if show_panel() {
                            close();
                        } else {
                            open.set(true);
                        }
                    })
                    .child(gui::text_bound(move || launcher_label.get())),
            );
        gui::deferred_at(move || placement(position.get()), body)
    })
    .into_element()
}
