//! Voice full screen.

use super::live_captions::{LiveCaptionsProps, hint, live_captions, panel, status_text, voice_action};
use super::transcript::TranscriptSegment;
use super::voice_controls::{VoiceControlsProps, voice_controls};
use super::voice_orb::VoiceOrbProps;
use super::voice_session::VoiceSessionState;
use super::voice_widget::{
    VoiceOrbFactory, VoicePosition, call_clock, call_orb, is_call_active, letter, orb_state, placement, state_label,
};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Availability of the camera in the full-screen voice view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceCameraStatus {
    /// The camera is ready.
    #[default]
    Ready,
    /// The camera is starting.
    Starting,
    /// Camera access is blocked.
    Blocked,
}

/// Inputs and callbacks for voice full screen.
#[derive(Clone)]
#[non_exhaustive]
pub struct VoiceFullscreenProps {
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
    captions: gui::Bind<bool>,
    camera: gui::Bind<bool>,
    screen_share: gui::Bind<bool>,
    camera_media: Option<Element>,
    screen_media: Option<Element>,
    camera_status: Value<VoiceCameraStatus>,
    camera_message: Value<String>,
    on_close: Option<gui::Callback<()>>,
    controls: VoiceControlsProps,
}

impl Default for VoiceFullscreenProps {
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
            position: Value::Fixed(VoicePosition::Contained),
            captions: gui::Bind::default_value(true),
            camera: gui::Bind::default_value(false),
            screen_share: gui::Bind::default_value(false),
            camera_media: None,
            screen_media: None,
            camera_status: Value::Fixed(VoiceCameraStatus::Ready),
            camera_message: Value::Fixed("Check camera permissions and try again.".to_owned()),
            on_close: None,
            controls: VoiceControlsProps::default(),
        }
    }
}

impl VoiceFullscreenProps {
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

    /// Initial captions value when the component owns it.
    #[must_use]
    pub fn default_captions(mut self, value: bool) -> Self {
        self.captions = self.captions.with_default(value);
        self
    }

    /// Reports a change to captions.
    #[must_use]
    pub fn on_captions_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.captions = self.captions.on_change(callback);
        self
    }

    /// Initial camera value when the component owns it.
    #[must_use]
    pub fn default_camera(mut self, value: bool) -> Self {
        self.camera = self.camera.with_default(value);
        self
    }

    /// Reports a change to camera.
    #[must_use]
    pub fn on_camera_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.camera = self.camera.on_change(callback);
        self
    }

    /// Initial screen share value when the component owns it.
    #[must_use]
    pub fn default_screen_share(mut self, value: bool) -> Self {
        self.screen_share = self.screen_share.with_default(value);
        self
    }

    /// Reports a change to screen share.
    #[must_use]
    pub fn on_screen_share_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.screen_share = self.screen_share.on_change(callback);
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

    /// Sets captions.
    #[must_use]
    pub fn captions(mut self, value: gui::Bind<bool>) -> Self {
        self.captions = value;
        self
    }

    /// Sets camera.
    #[must_use]
    pub fn camera(mut self, value: gui::Bind<bool>) -> Self {
        self.camera = value;
        self
    }

    /// Sets screen share.
    #[must_use]
    pub fn screen_share(mut self, value: gui::Bind<bool>) -> Self {
        self.screen_share = value;
        self
    }

    /// Sets camera media.
    #[must_use]
    pub fn camera_media(mut self, value: Option<Element>) -> Self {
        self.camera_media = value;
        self
    }

    /// Sets screen media.
    #[must_use]
    pub fn screen_media(mut self, value: Option<Element>) -> Self {
        self.screen_media = value;
        self
    }

    /// Sets camera status.
    #[must_use]
    pub fn camera_status<M>(mut self, value: impl IntoValue<VoiceCameraStatus, M>) -> Self {
        self.camera_status = value.into_value();
        self
    }

    /// Sets camera message.
    #[must_use]
    pub fn camera_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.camera_message = value.into_value();
        self
    }

    /// Sets on close.
    #[must_use]
    pub fn on_close(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_close = Some(value.into());
        self
    }

    /// Sets controls.
    #[must_use]
    pub fn controls(mut self, value: VoiceControlsProps) -> Self {
        self.controls = value;
        self
    }
}

/// Mounts voice full screen.
#[must_use]
pub fn voice_fullscreen(props: VoiceFullscreenProps) -> Element {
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
        let captions = props.captions;
        let camera = props.camera;
        let screen_share = props.screen_share;
        let camera_media = props.camera_media;
        let screen_media = props.screen_media;
        let camera_status = gui::Computed::new(super::parts::live(&props.camera_status));
        let camera_message = gui::Computed::new(super::parts::live(&props.camera_message));
        let on_close = props.on_close;
        let controls = props.controls;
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

        let captions = gui::once::use_model(captions);
        let camera = gui::once::use_model(camera);
        let share = gui::once::use_model(screen_share);
        let has_close = on_close.is_some();
        let close_key = on_close.clone();
        let button = on_close;
        let camera_view = camera_media.unwrap_or_else(|| hint(|| "Camera feed unavailable".to_owned()).into_element());
        let screen_view =
            screen_media.unwrap_or_else(|| hint(|| "Waiting for shared screen".to_owned()).into_element());
        let body = panel("voice-fullscreen")
            .min_height(420.0)
            .width(pct(100.0))
            .role(gui::Role::Region)
            .aria_label(move || Some(agent_name.get()))
            .on_key_down(move |event| {
                if event.is(gui::NamedKey::Escape)
                    && let Some(callback) = &close_key
                {
                    callback.call(());
                    return true;
                }
                if letter(event, "m") {
                    if !event.repeat {
                        mute();
                    }
                    return true;
                }
                if letter(event, "c") {
                    if !event.repeat {
                        captions.set(!captions.get_untracked().unwrap_or_default());
                    }
                    return true;
                }
                false
            })
            .child(
                crate::observability::parts::row(8.0)
                    .justify_content(Justify::Between)
                    .child(gui::text_bound(move || agent_name.get()).font_weight(600))
                    .child(has_close.then(|| {
                        voice_action(
                            "voice-fullscreen-close",
                            || "Minimize".to_owned(),
                            || true,
                            move || {
                                if let Some(callback) = &button {
                                    callback.call(());
                                }
                            },
                        )
                    })),
            )
            .child(hint(move || agent_detail.get()))
            .child(status_text(move || state_label(state.get(), error_message.get())))
            .child(hint(clock))
            .child(gui::component::show(
                move || share.get().unwrap_or_default(),
                move || {
                    panel("voice-fullscreen-share")
                        .animation(crate::motion::enter(0.22))
                        .aria_label("Shared screen")
                        .child(screen_view.clone())
                },
            ))
            .child(call_orb(
                levels,
                orb.or_else(|| {
                    Some(std::rc::Rc::new(|p| {
                        super::particle_orb::particle_orb(
                            super::particle_orb::ParticleOrbProps::default()
                                .state(super::parts::live(&p.state))
                                .input_level(super::parts::live(&p.input_level))
                                .output_level(super::parts::live(&p.output_level))
                                .pause_control(Some(false)),
                        )
                    }))
                }),
                can_interrupt,
                state,
                on_interrupt,
            ))
            .child(gui::component::show(
                move || camera.get().unwrap_or_default(),
                move || {
                    let ready = camera_view.clone();
                    panel("voice-fullscreen-camera")
                        .animation(crate::motion::enter(0.18))
                        .aria_label("Self view")
                        .child(gui::component::dynamic_view(
                            move || camera_status.get(),
                            move |status| match status {
                                VoiceCameraStatus::Starting => shadcn::spinner().into_element(),
                                VoiceCameraStatus::Ready => ready.clone(),
                                VoiceCameraStatus::Blocked => gui::text_bound(move || camera_message.get())
                                    .role(gui::Role::Alert)
                                    .into_element(),
                            },
                        ))
                },
            ))
            .child(gui::div().height(76.0).child(gui::component::show(
                move || captions.get().unwrap_or_default(),
                move || {
                    live_captions(
                        LiveCaptionsProps::default()
                            .segments(move || segments.get())
                            .agent_label(move || agent_name.get())
                            .user_label(move || user_label.get()),
                    )
                },
            )))
            .child(voice_controls(
                controls
                    .muted(move || muted.get().unwrap_or_default())
                    .on_muted_change(move |on| muted.set(on))
                    .input_level(move || input_level.get())
                    .captions(move || captions.get().unwrap_or_default())
                    .on_captions_change(move |on| captions.set(on)),
            ))
            .child(
                crate::observability::parts::row(6.0)
                    .child(voice_action(
                        "voice-fullscreen-toggle-camera",
                        move || {
                            if camera.get().unwrap_or_default() {
                                "Turn camera off"
                            } else {
                                "Turn camera on"
                            }
                            .to_owned()
                        },
                        || true,
                        move || camera.set(!camera.get_untracked().unwrap_or_default()),
                    ))
                    .child(voice_action(
                        "voice-fullscreen-toggle-share",
                        move || {
                            if share.get().unwrap_or_default() {
                                "Stop sharing"
                            } else {
                                "Share screen"
                            }
                            .to_owned()
                        },
                        || true,
                        move || share.set(!share.get_untracked().unwrap_or_default()),
                    )),
            )
            .child(gui::component::show(
                move || state.get() == VoiceSessionState::Idle,
                move || {
                    let callback = on_start.clone();
                    voice_action(
                        "voice-fullscreen-start",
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
                },
            ))
            .child(gui::component::show(
                move || matches!(state.get(), VoiceSessionState::Error | VoiceSessionState::Ended),
                move || {
                    let callback = on_reconnect.clone();
                    voice_action(
                        "voice-fullscreen-reconnect",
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
                        "voice-fullscreen-end",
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
            ));
        gui::deferred_at(move || placement(position.get()), body)
    })
    .into_element()
}
