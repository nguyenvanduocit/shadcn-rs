//! Camera voice view.

use super::call_screen::call_action;
use super::live_captions::{LiveCaptionsProps, hint, live_captions, panel, status_text, voice_action};
use super::transcript::TranscriptSegment;
use super::voice_orb::VoiceOrbState;
use super::voice_widget::{call_clock, letter, mute_button};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// How the camera frame fits inside the preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CameraFit {
    /// Fill the preview and crop any excess.
    #[default]
    Cover,
    /// Fit the entire frame inside the preview.
    Contain,
}
/// State of the camera and voice view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CameraVoiceStatus {
    /// The camera is starting.
    #[default]
    Starting,
    /// The camera is live.
    Live,
    /// The camera is turned off.
    Off,
    /// Camera access is blocked.
    Blocked,
    /// The camera encountered an error.
    Error,
    /// The session has ended.
    Ended,
}
/// A labeled point or region in the camera frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraMark {
    /// Marker identifier.
    pub id: String,
    /// Label shown for the marker.
    pub label: String,
    /// Additional information shown for the marker.
    pub detail: String,
    /// Horizontal center of the marker as a fraction of frame width.
    pub x: f32,
    /// Vertical center of the marker as a fraction of frame height.
    pub y: f32,
    /// Optional marker width as a fraction of frame width.
    pub width: Option<f32>,
    /// Optional marker height as a fraction of frame height.
    pub height: Option<f32>,
}

/// Inputs and callbacks for camera voice view.
#[derive(Clone)]
#[non_exhaustive]
pub struct CameraVoiceViewProps {
    media: Option<Element>,
    media_aspect: Value<f32>,
    mirrored: Value<bool>,
    fit: Value<CameraFit>,
    status: Value<CameraVoiceStatus>,
    voice_state: Value<VoiceOrbState>,
    segments: Value<Vec<TranscriptSegment>>,
    marks: Value<Vec<CameraMark>>,
    pointing: Value<Option<String>>,
    capture_key: Value<Option<String>>,
    looking: Value<bool>,
    agent_name: Value<String>,
    user_label: Value<String>,
    started_at: Value<Option<u64>>,
    ended_at: Value<Option<u64>>,
    muted: gui::Bind<bool>,
    captions: gui::Bind<bool>,
    on_camera_change: Option<gui::Callback<bool>>,
    on_flip_camera: Option<gui::Callback<()>>,
    on_end: Option<gui::Callback<()>>,
    on_reconnect: Option<gui::Callback<()>>,
    on_retry_camera: Option<gui::Callback<()>>,
    on_start: Option<gui::Callback<()>>,
    blocked_message: Value<String>,
    error_message: Value<String>,
}

impl Default for CameraVoiceViewProps {
    fn default() -> Self {
        Self {
            media: None,
            media_aspect: Value::Fixed(1.7777778),
            mirrored: Value::Fixed(false),
            fit: Value::Fixed(CameraFit::Cover),
            status: Value::Fixed(CameraVoiceStatus::Starting),
            voice_state: Value::Fixed(VoiceOrbState::Listening),
            segments: Value::Fixed(Vec::new()),
            marks: Value::Fixed(Vec::new()),
            pointing: Value::Fixed(None),
            capture_key: Value::Fixed(None),
            looking: Value::Fixed(false),
            agent_name: Value::Fixed("Assistant".to_owned()),
            user_label: Value::Fixed("You".to_owned()),
            started_at: Value::Fixed(None),
            ended_at: Value::Fixed(None),
            muted: gui::Bind::default_value(false),
            captions: gui::Bind::default_value(true),
            on_camera_change: None,
            on_flip_camera: None,
            on_end: None,
            on_reconnect: None,
            on_retry_camera: None,
            on_start: None,
            blocked_message: Value::Fixed("Allow camera access to share video.".to_owned()),
            error_message: Value::Fixed("The camera connection was lost.".to_owned()),
        }
    }
}

impl CameraVoiceViewProps {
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

    /// Sets media.
    #[must_use]
    pub fn media(mut self, value: Option<Element>) -> Self {
        self.media = value;
        self
    }

    /// Sets media aspect.
    #[must_use]
    pub fn media_aspect<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.media_aspect = value.into_value();
        self
    }

    /// Sets mirrored.
    #[must_use]
    pub fn mirrored<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.mirrored = value.into_value();
        self
    }

    /// Sets fit.
    #[must_use]
    pub fn fit<M>(mut self, value: impl IntoValue<CameraFit, M>) -> Self {
        self.fit = value.into_value();
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<CameraVoiceStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets voice state.
    #[must_use]
    pub fn voice_state<M>(mut self, value: impl IntoValue<VoiceOrbState, M>) -> Self {
        self.voice_state = value.into_value();
        self
    }

    /// Sets segments.
    #[must_use]
    pub fn segments<M>(mut self, value: impl IntoValue<Vec<TranscriptSegment>, M>) -> Self {
        self.segments = value.into_value();
        self
    }

    /// Sets marks.
    #[must_use]
    pub fn marks<M>(mut self, value: impl IntoValue<Vec<CameraMark>, M>) -> Self {
        self.marks = value.into_value();
        self
    }

    /// Sets pointing.
    #[must_use]
    pub fn pointing<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.pointing = value.into_value();
        self
    }

    /// Sets capture key.
    #[must_use]
    pub fn capture_key<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.capture_key = value.into_value();
        self
    }

    /// Sets looking.
    #[must_use]
    pub fn looking<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.looking = value.into_value();
        self
    }

    /// Sets agent name.
    #[must_use]
    pub fn agent_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_name = value.into_value();
        self
    }

    /// Sets user label.
    #[must_use]
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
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

    /// Sets muted.
    #[must_use]
    pub fn muted(mut self, value: gui::Bind<bool>) -> Self {
        self.muted = value;
        self
    }

    /// Sets captions.
    #[must_use]
    pub fn captions(mut self, value: gui::Bind<bool>) -> Self {
        self.captions = value;
        self
    }

    /// Sets on camera change.
    #[must_use]
    pub fn on_camera_change(mut self, value: impl Into<gui::Callback<bool>>) -> Self {
        self.on_camera_change = Some(value.into());
        self
    }

    /// Sets on flip camera.
    #[must_use]
    pub fn on_flip_camera(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_flip_camera = Some(value.into());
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

    /// Sets on retry camera.
    #[must_use]
    pub fn on_retry_camera(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_retry_camera = Some(value.into());
        self
    }

    /// Sets on start.
    #[must_use]
    pub fn on_start(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_start = Some(value.into());
        self
    }

    /// Sets blocked message.
    #[must_use]
    pub fn blocked_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.blocked_message = value.into_value();
        self
    }

    /// Sets error message.
    #[must_use]
    pub fn error_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_message = value.into_value();
        self
    }
}

/// Mounts camera voice view.
#[must_use]
pub fn camera_voice_view(props: CameraVoiceViewProps) -> Element {
    gui::once::component(move || {
        let media = props.media;
        let media_aspect = gui::Computed::new(super::parts::live(&props.media_aspect));
        let mirrored = gui::Computed::new(super::parts::live(&props.mirrored));
        let fit = gui::Computed::new(super::parts::live(&props.fit));
        let status = gui::Computed::new(super::parts::live(&props.status));
        let voice_state = gui::Computed::new(super::parts::live(&props.voice_state));
        let segments = gui::Computed::new(super::parts::live(&props.segments));
        let marks = gui::Computed::new(super::parts::live(&props.marks));
        let pointing = gui::Computed::new(super::parts::live(&props.pointing));
        let capture_key = gui::Computed::new(super::parts::live(&props.capture_key));
        let looking = gui::Computed::new(super::parts::live(&props.looking));
        let agent_name = gui::Computed::new(super::parts::live(&props.agent_name));
        let user_label = gui::Computed::new(super::parts::live(&props.user_label));
        let started_at = gui::Computed::new(super::parts::live(&props.started_at));
        let ended_at = gui::Computed::new(super::parts::live(&props.ended_at));
        let muted = props.muted;
        let captions = props.captions;
        let on_camera_change = props.on_camera_change;
        let on_flip_camera = props.on_flip_camera;
        let on_end = props.on_end;
        let on_reconnect = props.on_reconnect;
        let on_retry_camera = props.on_retry_camera;
        let on_start = props.on_start;
        let blocked_message = gui::Computed::new(super::parts::live(&props.blocked_message));
        let error_message = gui::Computed::new(super::parts::live(&props.error_message));
        let mute = gui::once::use_model(muted);
        let captions = gui::once::use_model(captions);
        let clock = call_clock(started_at, ended_at);
        let c = crate::theme::use_chatcn();
        let place = gui::Signal::new(gui::Bounds::default());
        let width = move || plane(place.get(), media_aspect.get(), fit.get()).0;
        let height = move || plane(place.get(), media_aspect.get(), fit.get()).1;
        let left = move || (place.get().width - width()) * 0.5;
        let top = move || (place.get().height - height()) * 0.5;
        let flash = gui::Signal::new(0_u64);
        let _capture = gui::watch(
            move || capture_key.get(),
            move |key, _| {
                if key.is_some() {
                    flash.set(flash.get_untracked().wrapping_add(1));
                }
            },
        );
        let selected = gui::Computed::new(move || {
            pointing.get().and_then(|id| {
                marks.with(|marks| {
                    marks
                        .iter()
                        .find(|item| item.id == id && item.x.is_finite() && item.y.is_finite())
                        .cloned()
                })
            })
        });
        let end = on_end.clone();
        let silence = move || mute.set(!mute.get_untracked().unwrap_or_default());
        let media_frame = media.unwrap_or_else(|| hint(|| "No camera frame".to_owned()).into_element());
        let is_live = move || status.get() == CameraVoiceStatus::Live;
        let start = crate::evals::scores_parts::OnePress::new(move || status.get());
        panel("camera-voice-view")
            .on_key_down(move |e| {
                if e.is(gui::NamedKey::Escape)
                    && is_live()
                    && let Some(end) = &end
                {
                    if start.take() {
                        end.call(());
                    }
                    return true;
                }
                if letter(e, "m") && is_live() {
                    if !e.repeat {
                        silence();
                    }
                    return true;
                }
                if letter(e, "c") && is_live() {
                    if !e.repeat {
                        captions.set(!captions.get_untracked().unwrap_or_default());
                    }
                    return true;
                }
                false
            })
            .child(
                crate::observability::parts::row(8.0)
                    .child(gui::text_bound(move || agent_name.get()).font_weight(600))
                    .child(status_text(move || {
                        if looking.get() && is_live() {
                            "Looking".to_owned()
                        } else {
                            match status.get() {
                                CameraVoiceStatus::Starting => "Starting camera",
                                CameraVoiceStatus::Live => voice_state.get().label(),
                                CameraVoiceStatus::Off => "Camera off",
                                CameraVoiceStatus::Blocked => "Camera blocked",
                                CameraVoiceStatus::Error => "Camera error",
                                CameraVoiceStatus::Ended => "Call ended",
                            }
                            .to_owned()
                        }
                    }))
                    .child(hint(clock)),
            )
            .child(
                gui::div()
                    .named("camera-voice-view-frame")
                    .position(Position::Relative)
                    .width(pct(100.0))
                    .height(270.0)
                    .radius(move || c.get().radius.md)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().inset)
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        if place.get_untracked() != *b {
                            place.set(*b);
                        }
                    })
                    .child(gui::component::show(is_live, move || {
                        gui::div()
                            .position(Position::Absolute)
                            .left(left)
                            .top(top)
                            .width(width)
                            .height(height)
                            .child(
                                gui::div()
                                    .size(pct(100.0))
                                    .scale_x(move || if mirrored.get() { -1.0 } else { 1.0 })
                                    .child(media_frame.clone()),
                            )
                            .child(gui::component::show(
                                move || selected.get().is_some(),
                                move || {
                                    let x = move || {
                                        selected.with(|mark| {
                                            mark.as_ref().map_or(0.5, |m| {
                                                if mirrored.get() {
                                                    1.0 - m.x.clamp(0.0, 1.0)
                                                } else {
                                                    m.x.clamp(0.0, 1.0)
                                                }
                                            })
                                        })
                                    };
                                    let y = move || {
                                        selected.with(|mark| mark.as_ref().map_or(0.5, |m| m.y.clamp(0.0, 1.0)))
                                    };
                                    let dimensions = move || {
                                        selected.with(|mark| {
                                            let mark = mark.as_ref()?;
                                            let w = mark.width.filter(|v| v.is_finite() && *v > 0.0)?;
                                            let h = mark.height.filter(|v| v.is_finite() && *v > 0.0)?;
                                            Some((w.min(1.0) * width(), h.min(1.0) * height()))
                                        })
                                    };
                                    gui::div()
                                        .position(Position::Absolute)
                                        .named("camera-voice-view-mark")
                                        .left(move || x() * width())
                                        .top(move || y() * height())
                                        .transition(Properties::INSET)
                                        .duration_ms(move || if crate::motion::reduced() { 0.0 } else { 450.0 })
                                        .ease(crate::motion::EASE_IN_OUT)
                                        .child(gui::component::show(
                                            move || dimensions().is_some(),
                                            move || {
                                                gui::div()
                                                    .aria_hidden(true)
                                                    .position(Position::Absolute)
                                                    .left(move || {
                                                        if mirrored.get() {
                                                            -dimensions().map_or(0.0, |d| d.0)
                                                        } else {
                                                            0.0
                                                        }
                                                    })
                                                    .top(0.0)
                                                    .width(move || dimensions().map_or(0.0, |d| d.0))
                                                    .height(move || dimensions().map_or(0.0, |d| d.1))
                                                    .border(1.0)
                                                    .radius(4.0)
                                                    .border_color(move || c.get().accent)
                                            },
                                        ))
                                        .child(gui::div().size(9.0).radius(999.0).background(move || c.get().accent))
                                        .child(
                                            panel("camera-voice-view-mark-label")
                                                .padding(6.0)
                                                .child(gui::text_bound(move || {
                                                    selected.with(|mark| {
                                                        mark.as_ref().map_or_else(String::new, |m| m.label.clone())
                                                    })
                                                }))
                                                .child(hint(move || {
                                                    selected.with(|mark| {
                                                        mark.as_ref().map_or_else(String::new, |m| m.detail.clone())
                                                    })
                                                })),
                                        )
                                },
                            ))
                            .child(gui::component::dynamic_view(
                                move || flash.get(),
                                move |revision| {
                                    (*revision > 0).then(|| {
                                        gui::div()
                                            .position(Position::Absolute)
                                            .inset(0.0)
                                            .aria_hidden(true)
                                            .pass_through()
                                            .border(2.0)
                                            .border_color(move || c.get().fg)
                                            .opacity(0.0)
                                            .animation(gui::Animation::new(
                                                vec![gui::motion::Keyframe::new(
                                                    0.0,
                                                    gui::motion::Pose::default().opacity(Some(1.0)),
                                                )],
                                                0.65,
                                                crate::motion::EASE_OUT,
                                            ))
                                    })
                                },
                            ))
                    }))
                    .child(gui::component::show(
                        move || status.get() == CameraVoiceStatus::Starting,
                        shadcn::spinner,
                    ))
                    .child(gui::component::show(
                        move || matches!(status.get(), CameraVoiceStatus::Blocked | CameraVoiceStatus::Error),
                        move || {
                            gui::text_bound(move || {
                                if status.get() == CameraVoiceStatus::Blocked {
                                    blocked_message.get()
                                } else {
                                    error_message.get()
                                }
                            })
                            .role(gui::Role::Alert)
                        },
                    )),
            )
            .child(gui::component::show(
                move || captions.get().unwrap_or_default(),
                move || {
                    live_captions(
                        LiveCaptionsProps::default()
                            .segments(move || segments.get())
                            .agent_label(move || agent_name.get())
                            .user_label(move || user_label.get())
                            .variant(super::live_captions::CaptionVariant::Overlay),
                    )
                },
            ))
            .child(gui::component::show(is_live, move || {
                mute_button(mute, "camera-voice-view-mute")
            }))
            .child(call_action(
                "camera-voice-view-start",
                "Start call",
                move || status.get() == CameraVoiceStatus::Off,
                on_start,
                start,
            ))
            .child(call_action("camera-voice-view-end", "End call", is_live, on_end, start))
            .child(call_action(
                "camera-voice-view-retry",
                "Retry camera",
                move || status.get() == CameraVoiceStatus::Blocked,
                on_retry_camera,
                start,
            ))
            .child(call_action(
                "camera-voice-view-reconnect",
                "Reconnect",
                move || status.get() == CameraVoiceStatus::Error,
                on_reconnect,
                start,
            ))
            .child(on_flip_camera.map(|f| {
                voice_action(
                    "camera-voice-view-flip",
                    || "Flip camera".to_owned(),
                    is_live,
                    move || {
                        f.call(());
                    },
                )
            }))
            .child(on_camera_change.map(|f| {
                voice_action(
                    "camera-voice-view-camera",
                    move || if is_live() { "Turn camera off" } else { "Turn camera on" }.to_owned(),
                    move || matches!(status.get(), CameraVoiceStatus::Off | CameraVoiceStatus::Live),
                    move || {
                        f.call(!is_live());
                    },
                )
            }))
    })
    .into_element()
}

fn plane(bounds: gui::Bounds, aspect: f32, fit: CameraFit) -> (f32, f32) {
    let aspect = if aspect > 0.0 && aspect.is_finite() {
        aspect
    } else {
        1.7777778
    };
    let needed = bounds.height * aspect;
    let width = match fit {
        CameraFit::Cover => bounds.width.max(needed),
        CameraFit::Contain => bounds.width.min(needed),
    };
    (width, width / aspect)
}
