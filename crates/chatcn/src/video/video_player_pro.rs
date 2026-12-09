//! Frame review, shuttle playback and loop ranges over host-decoded video.
use super::frame_scrubber::{
    FrameScrubberProps, ScrubberVariant, VideoTimeFormat, display_time, frame_scrubber, snapped,
};
use super::parts::{
    ClipSource, Timer, VideoFrame, VideoMarker, VideoSpan, action, animate, clamp, col, local, panel, picture, row,
    status, toggle,
};
use super::timecode::frame_to_seconds;
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{NamedKey, Role, Signal};
/// Source availability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoPlayerStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The loading case.
    Loading,
    /// The error case.
    Error,
}
/// Player control and status labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoPlayerLabels {
    /// The play for this record.
    pub play: String,
    /// The pause for this record.
    pub pause: String,
    /// Whether data is loading.
    pub loading: String,
    /// The empty for this record.
    pub empty: String,
    /// The failure for this record.
    pub failure: String,
    /// The loop label for this record.
    pub loop_label: String,
    /// The mute for this record.
    pub mute: String,
}
impl Default for VideoPlayerLabels {
    fn default() -> Self {
        Self {
            play: "Play".into(),
            pause: "Pause".into(),
            loading: "Loading clip".into(),
            empty: "No clip yet".into(),
            failure: "Clip could not be loaded".into(),
            loop_label: "Loop".into(),
            mute: "Mute".into(),
        }
    }
}
impl VideoPlayerLabels {
    setters!(play: String, pause: String, loading: String, empty: String, failure: String, loop_label: String, mute: String);
}
/// Inputs for [`video_player_pro`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoPlayerProProps {
    /// The source for this configuration.
    pub source: Option<ClipSource>,
    /// The time for this configuration.
    pub time: Option<f64>,
    /// Initial time when uncontrolled.
    pub default_time: f64,
    /// Callback invoked for time change.
    pub on_time_change: Option<gui::Callback<f64>>,
    /// The playing for this configuration.
    pub playing: Option<bool>,
    /// Initial playing when uncontrolled.
    pub default_playing: bool,
    /// Callback invoked for playing change.
    pub on_playing_change: Option<gui::Callback<bool>>,
    /// The rate for this configuration.
    pub rate: Option<f64>,
    /// Initial rate when uncontrolled.
    pub default_rate: f64,
    /// Callback invoked for rate change.
    pub on_rate_change: Option<gui::Callback<f64>>,
    /// The looped for this configuration.
    pub looped: Option<bool>,
    /// Initial looped when uncontrolled.
    pub default_looped: bool,
    /// Callback invoked for looped change.
    pub on_looped_change: Option<gui::Callback<bool>>,
    /// The range for this configuration.
    pub range: Option<VideoSpan>,
    /// Initial range when uncontrolled.
    pub default_range: Option<VideoSpan>,
    /// Callback invoked for range change.
    pub on_range_change: Option<gui::Callback<Option<VideoSpan>>>,
    /// The format for this configuration.
    pub format: VideoTimeFormat,
    /// The thumbnails for this configuration.
    pub thumbnails: Vec<VideoFrame>,
    /// The markers for this configuration.
    pub markers: Vec<VideoMarker>,
    /// The status for this configuration.
    pub status: VideoPlayerStatus,
    /// Error message, if any.
    pub error: Option<String>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// Callback invoked for full screen.
    pub on_full_screen: Option<gui::Callback<bool>>,
    /// Callback invoked for mute.
    pub on_mute: Option<gui::Callback<bool>>,
    /// Display label.
    pub label: String,
    /// The labels for this configuration.
    pub labels: VideoPlayerLabels,
    /// Whether to show the stage.
    pub show_stage: bool,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for VideoPlayerProProps {
    fn default() -> Self {
        Self {
            source: Default::default(),
            time: Default::default(),
            default_time: Default::default(),
            on_time_change: Default::default(),
            playing: Default::default(),
            default_playing: Default::default(),
            on_playing_change: Default::default(),
            rate: Default::default(),
            default_rate: 1.0,
            on_rate_change: Default::default(),
            looped: Default::default(),
            default_looped: Default::default(),
            on_looped_change: Default::default(),
            range: Default::default(),
            default_range: Default::default(),
            on_range_change: Default::default(),
            format: Default::default(),
            thumbnails: Default::default(),
            markers: Default::default(),
            status: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            on_full_screen: Default::default(),
            on_mute: Default::default(),
            label: "Video player".into(),
            labels: Default::default(),
            show_stage: true,
            disabled: Default::default(),
        }
    }
}
impl VideoPlayerProProps {
    setters!(source: Option<ClipSource>, time: Option<f64>, default_time: f64, playing: Option<bool>, default_playing: bool, rate: Option<f64>, default_rate: f64, looped: Option<bool>, default_looped: bool, range: Option<VideoSpan>, default_range: Option<VideoSpan>, format: VideoTimeFormat, thumbnails: Vec<VideoFrame>, markers: Vec<VideoMarker>, status: VideoPlayerStatus, error: Option<String>, label: String, labels: VideoPlayerLabels, show_stage: bool, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_time_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_time_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_playing_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_playing_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_rate_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_rate_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_looped_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_looped_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_range_change(mut self, handler: impl Fn(Option<VideoSpan>) + 'static) -> Self {
        self.on_range_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_full_screen(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_full_screen = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_mute(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_mute = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the video player pro.
pub fn video_player_pro<M>(props: impl IntoValue<VideoPlayerProProps, M>) -> Element {
    let props: Value<VideoPlayerProProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let (time, set_time) = local(data.with_untracked(|p| p.default_time), move || data.with(|p| p.time));
        let (playing, set_playing) = local(data.with_untracked(|p| p.default_playing), move || {
            data.with(|p| p.playing)
        });
        let (rate, set_rate) = local(data.with_untracked(|p| p.default_rate), move || data.with(|p| p.rate));
        let (looped, set_loop) = local(data.with_untracked(|p| p.default_looped), move || {
            data.with(|p| p.looped)
        });
        let (span, set_span) = local(data.with_untracked(|p| p.default_range), move || {
            data.with(|p| p.range.map(Some))
        });
        let format_override = Signal::new(None::<VideoTimeFormat>);
        let muted = Signal::new(false);
        let full = Signal::new(false);
        let k_down = Signal::new(false);
        let source = Computed::new(move || data.with(|p| p.source.clone()));
        let duration = move || source.with(|p| p.as_ref().map_or(0.0, ClipSource::duration));
        let fps = move || source.with(|p| p.as_ref().map(|s| s.fps).unwrap_or_default());
        let ready = move || {
            data.with(|p| p.status == VideoPlayerStatus::Ready && !p.disabled)
                && source.with(Option::is_some)
                && duration() > 0.0
        };
        let blocked = move || !ready();
        let format = move || format_override.get().unwrap_or_else(|| data.with(|p| p.format));
        let at = move || clamp(time(), 0.0, duration());
        let seek = move |v: f64| {
            set_time(
                gui::untrack(|| snapped(v, duration(), fps())),
                latest.now(|p| p.on_time_change.clone()),
            )
        };
        let active = move || ready() && playing();
        let set_play = move |on| set_playing(on, latest.now(|p| p.on_playing_change.clone()));
        let play = move || {
            if !gui::untrack(ready) {
                return;
            }
            let on = gui::untrack(playing);
            if !on && gui::untrack(at) >= gui::untrack(duration) {
                seek(0.0);
            }
            set_play(!on);
        };
        let play_from = Signal::new(None::<f64>);
        let _changed = gui::watch(at, move |&at, _| play_from.set(Some(at)));
        animate(active, move |delta| {
            let length = gui::untrack(duration);
            let speed = gui::untrack(rate);
            let speed = if speed.is_finite() { speed.clamp(-8.0, 8.0) } else { 1.0 };
            let mut next = play_from.get_untracked().unwrap_or_else(|| gui::untrack(at)) + delta * speed;
            let bounds = gui::untrack(span)
                .unwrap_or(VideoSpan {
                    start: 0.0,
                    end: length,
                })
                .bounded(length);
            let wrap = gui::untrack(looped) && bounds.length() > 0.0;
            if wrap && (next < bounds.start || next >= bounds.end) {
                next = bounds.start + (next - bounds.start).rem_euclid(bounds.length());
            } else if !wrap && (next <= 0.0 && speed < 0.0 || next >= length && speed > 0.0) {
                next = clamp(next, 0.0, length);
                set_play(false);
            }
            play_from.set(Some(next));
            set_time(next, latest.now(|p| p.on_time_change.clone()));
        });
        let range_edit = move |end: Option<bool>| {
            let duration = gui::untrack(duration);
            let at = gui::untrack(at);
            let mut bounds = gui::untrack(span)
                .unwrap_or(VideoSpan {
                    start: 0.0,
                    end: duration,
                })
                .bounded(duration);
            match end {
                Some(true) => {
                    bounds.end = at;
                    bounds.start = bounds.start.min(at);
                }
                Some(false) => {
                    bounds.start = at;
                    bounds.end = bounds.end.max(at);
                }
                None => {}
            }
            set_span(end.map(|_| bounds), latest.now(|p| p.on_range_change.clone()));
        };
        let toggle_mute = move || {
            let next = !muted.get_untracked();
            muted.set(next);
            if let Some(f) = latest.now(|p| p.on_mute.clone()) {
                f.call(next);
            }
        };
        let toggle_full = move || {
            if let Some(f) = latest.now(|p| p.on_full_screen.clone()) {
                let next = !full.get_untracked();
                full.set(next);
                f.call(next);
            }
        };
        let key = move |e: &gui::KeyEvent| {
            if gui::untrack(blocked) {
                return false;
            }
            let name = e.text.as_deref();
            if e.is(NamedKey::Space) || matches!(name, Some("k" | "K")) {
                if !e.repeat {
                    if !e.is(NamedKey::Space) {
                        k_down.set(true);
                    }
                    play();
                }
                return true;
            }
            let frame = frame_to_seconds(1, gui::untrack(fps));
            let step = if e.modifiers.shift { 1.0 } else { frame };
            let shuttle = match name {
                Some("j" | "J") => -1.0,
                Some("l" | "L") => 1.0,
                _ => 0.0,
            };
            if shuttle != 0.0 {
                if k_down.get_untracked() {
                    set_play(false);
                    seek(gui::untrack(at) + shuttle * step);
                } else if !e.repeat {
                    let old = gui::untrack(rate);
                    let speed = if gui::untrack(playing) && old.signum() == shuttle {
                        (old.abs() * 2.0).clamp(1.0, 8.0)
                    } else {
                        1.0
                    };
                    set_rate(shuttle * speed, latest.now(|p| p.on_rate_change.clone()));
                    set_play(true);
                }
                return true;
            }
            match name {
                Some("i" | "I") => range_edit(Some(false)),
                Some("o" | "O") => range_edit(Some(true)),
                Some("x" | "X") => range_edit(None),
                Some("f" | "F") => toggle_full(),
                Some("m" | "M") => toggle_mute(),
                Some(",") => {
                    set_play(false);
                    seek(gui::untrack(at) - step);
                }
                Some(".") => {
                    set_play(false);
                    seek(gui::untrack(at) + step);
                }
                _ => {
                    if let Some(next) =
                        super::parts::key_step(e, gui::untrack(at), 0.0, gui::untrack(duration), frame, 1.0, 5.0)
                    {
                        set_play(false);
                        seek(next);
                    } else {
                        return false;
                    }
                }
            }
            true
        };
        let loading_visible = Signal::new(false);
        let timer = Timer::scoped();
        let is_loading = move || data.with(|p| p.status == VideoPlayerStatus::Loading);
        let loading = move |on| {
            timer.stop();
            loading_visible.set(false);
            if on {
                timer.start(std::time::Duration::from_millis(300), move || loading_visible.set(true));
            }
        };
        if gui::untrack(is_loading) {
            let initialize = loading.clone();
            gui::component::after_layout(move || {
                if gui::untrack(is_loading) {
                    initialize(true);
                }
            });
        }
        let _loading = gui::watch(is_loading, move |&on, _| loading(on));
        panel("video-player-pro")
            .role(Role::Group)
            .aria_label(move || Some(data.with(|p| p.label.clone())))
            .on_key_down(key)
            .on_key_up(move |e| {
                if matches!(e.key,gui::Key::Character(ref k) if k.eq_ignore_ascii_case("k")) {
                    k_down.set(false);
                    true
                } else {
                    false
                }
            })
            .child(show(
                move || source.with(Option::is_some),
                move || {
                    col(4.0)
                        .child(show(
                            move || data.with(|p| p.show_stage),
                            move || {
                                picture(
                                    move || source.with(|s| s.as_ref().and_then(|s| s.frame_at(at()))),
                                    move || data.with(|p| p.label.clone()),
                                    || 200.0,
                                )
                                .animation(crate::motion::fade_in(0.2))
                            },
                        ))
                        .child(action(
                            "video-player-pro-play",
                            move || {
                                data.with(|p| {
                                    if playing() {
                                        p.labels.pause.clone()
                                    } else {
                                        p.labels.play.clone()
                                    }
                                })
                            },
                            blocked,
                            play,
                        ))
                },
            ))
            .child(show(
                move || {
                    !loading_visible.get()
                        && data.with(|p| p.status == VideoPlayerStatus::Ready)
                        && source.with(Option::is_none)
                },
                move || status(move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(show(
                move || loading_visible.get(),
                move || status(move || data.with(|p| p.labels.loading.clone())),
            ))
            .child(show(
                move || data.with(|p| p.status == VideoPlayerStatus::Error),
                move || {
                    col(5.0)
                        .role(Role::Alert)
                        .child(gui::text_bound(move || {
                            data.with(|p| p.error.clone().unwrap_or_else(|| p.labels.failure.clone()))
                        }))
                        .child(show(
                            move || data.with(|p| p.on_retry.is_some()),
                            move || {
                                super::parts::simple("video-player-pro-retry", "Retry", move || {
                                    if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                        f.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(frame_scrubber(move || {
                data.with(|p| {
                    FrameScrubberProps::default()
                        .variant(ScrubberVariant::Bar)
                        .duration(duration())
                        .fps(fps())
                        .value(Some(at()))
                        .format(format())
                        .disabled(blocked())
                        .source(p.source.clone())
                        .thumbnails(p.thumbnails.clone())
                        .markers(p.markers.clone())
                        .range(span())
                        .on_value_change(seek)
                })
            }))
            .child(
                row(5.0)
                    .flex_wrap(true)
                    .children([-1.0, 1.0].map(|direction| {
                        let (name, label) = if direction < 0.0 {
                            ("video-player-pro-back-frame", "Previous frame")
                        } else {
                            ("video-player-pro-next-frame", "Next frame")
                        };
                        action(
                            name,
                            move || label.into(),
                            blocked,
                            move || {
                                set_play(false);
                                seek(gui::untrack(at) + direction * frame_to_seconds(1, gui::untrack(fps)));
                            },
                        )
                    }))
                    .child(action(
                        "video-player-pro-format",
                        move || display_time(at(), fps(), format()),
                        blocked,
                        move || {
                            format_override.set(Some(match gui::untrack(format) {
                                VideoTimeFormat::Timecode => VideoTimeFormat::Clock,
                                VideoTimeFormat::Clock => VideoTimeFormat::Frames,
                                VideoTimeFormat::Frames => VideoTimeFormat::Timecode,
                            }));
                        },
                    ))
                    .child(toggle(
                        action(
                            "video-player-pro-loop",
                            move || data.with(|p| p.labels.loop_label.clone()),
                            blocked,
                            move || set_loop(!gui::untrack(looped), latest.now(|p| p.on_looped_change.clone())),
                        ),
                        looped,
                    ))
                    .child(toggle(
                        action(
                            "video-player-pro-mute",
                            move || data.with(|p| p.labels.mute.clone()),
                            blocked,
                            toggle_mute,
                        ),
                        move || muted.get(),
                    ))
                    .child(
                        action(
                            "video-player-pro-rate",
                            move || format!("{:.2}×", rate()),
                            blocked,
                            move || {
                                let next = match gui::untrack(rate) {
                                    v if v < 0.5 => 0.5,
                                    v if v < 1.0 => 1.0,
                                    v if v < 1.5 => 1.5,
                                    v if v < 2.0 => 2.0,
                                    _ => 0.5,
                                };
                                set_rate(next, latest.now(|p| p.on_rate_change.clone()));
                            },
                        )
                        .aria_label(move || Some(format!("Playback speed {:.2} times", rate()))),
                    )
                    .child(show(
                        move || data.with(|p| p.on_full_screen.is_some()),
                        move || {
                            toggle(
                                action(
                                    "video-player-pro-full-screen",
                                    move || {
                                        if full.get() {
                                            "Exit fullscreen".into()
                                        } else {
                                            "Fullscreen".into()
                                        }
                                    },
                                    blocked,
                                    toggle_full,
                                ),
                                move || full.get(),
                            )
                        },
                    )),
            )
            .child(status(move || {
                let loop_text = if looped() { " · loop on" } else { "" };
                let range = span()
                    .map(|r| format!(" · {:.2} to {:.2} seconds", r.start, r.end))
                    .unwrap_or_default();
                format!("{:.1}×{loop_text}{range}", rate())
            }))
    })
    .into_element()
}

/// A sized view of a host-decoded source.
pub fn clip_view(
    source: impl Fn() -> Option<ClipSource> + 'static,
    time: impl Fn() -> f64 + 'static,
    label: impl Fn() -> String + 'static,
) -> gui::Div {
    picture(move || source().and_then(|s| s.frame_at(time())), label, || 200.0)
}

/// The same keyboard, transport and scrubber controls without the picture.
pub fn player_controls<M>(props: impl IntoValue<VideoPlayerProProps, M>) -> Element {
    let props: Value<VideoPlayerProProps> = props.into_value();
    video_player_pro(move || crate::read(&props).show_stage(false))
}
