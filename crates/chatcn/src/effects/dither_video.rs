//! Dither host-supplied video frames and present camera states.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, unit, visible};
use super::pixel_image::{EffectRaster, corrected, grid, ordered, raster_cells};
use crate::data::parts::canvas;
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Callback, Color, Div, Live, Role, Signal, clock, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::time::Duration;

/// Capture or playback status reported by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoEffectStatus {
    /// A camera needs permission.
    Idle,
    /// The operating system is asking for permission.
    Requesting,
    /// Awaiting the first decoded frame.
    #[default]
    Loading,
    /// Frames are available.
    Ready,
    /// The user denied camera access.
    Denied,
    /// The camera is absent or in use.
    Unavailable,
    /// The source could not be decoded.
    Error,
}

/// Translatable video controls and notices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoEffectLabels {
    /// Camera permission action.
    pub camera: String,
    /// Outstanding permission request.
    pub requesting: String,
    /// Decode wait.
    pub loading: String,
    /// Permission failed.
    pub denied: String,
    /// Camera missing or busy.
    pub unavailable: String,
    /// File failed.
    pub error: String,
    /// Retry action.
    pub retry: String,
    /// Play action.
    pub play: String,
    /// Pause action.
    pub pause: String,
}
impl Default for VideoEffectLabels {
    fn default() -> Self {
        Self {
            camera: "Turn on camera".into(),
            requesting: "Waiting for camera permission…".into(),
            loading: "Loading video…".into(),
            denied: "Camera access is blocked. Allow access in system settings, then retry.".into(),
            unavailable: "Camera unavailable. Connect a camera or close the app using it.".into(),
            error: "Video unavailable. Check the source and retry.".into(),
            retry: "Retry".into(),
            play: "Play".into(),
            pause: "Pause".into(),
        }
    }
}

/// A host video stream, with commands that keep decoding and capture outside the UI.
#[derive(Clone, Default, PartialEq)]
pub struct VideoEffectInput {
    /// Latest decoded frame.
    pub frame: Option<EffectRaster>,
    /// Permission or decode status.
    pub status: VideoEffectStatus,
    /// Whether the source is a camera.
    pub camera: bool,
    /// Whether to request access at mount.
    pub auto_start: bool,
    /// Whether the host currently places the frame in its viewport.
    pub offscreen: bool,
    /// Camera permission or retry command.
    pub on_start: Option<Callback<()>>,
    /// Reports whether the host should produce frames.
    pub on_produce: Option<Callback<bool>>,
    /// Reports state transitions.
    pub on_status_change: Option<Callback<VideoEffectStatus>>,
    /// Localized strings.
    pub labels: VideoEffectLabels,
}

/// Quantization threshold pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DitherAlgorithm {
    /// 2 × 2 ordered.
    Bayer2,
    /// 4 × 4 ordered.
    Bayer4,
    /// 8 × 8 ordered.
    #[default]
    Bayer8,
    /// Stationary high-frequency threshold pattern.
    BlueNoise,
}

/// Coordinates of a playing frame and its pause control.
pub(super) struct VideoView {
    /// The frame for this record.
    pub frame: Signal<Option<EffectRaster>>,
    /// The playing for this record.
    pub playing: Computed<bool>,
    /// The controls for this record.
    pub controls: Div,
}

/// Provide video view handling for video view.
pub(super) fn video_view(
    input: impl Fn() -> VideoEffectInput + Copy + 'static,
    paused: gui::component::once::UseModel<bool>,
    pause_control: impl Fn() -> bool + Copy + 'static,
    fps: impl Fn() -> u8 + Copy + 'static,
    name: &'static str,
) -> VideoView {
    let frame = Signal::new(None::<EffectRaster>);
    let intent = Signal::new(false);
    let camera_started = Signal::new(false);
    let timer = Signal::new(None::<clock::TimerId>);
    let pending = Signal::new(None::<EffectRaster>);
    let playing = Computed::new(move || {
        let stream = input();
        !paused.get().unwrap_or(false)
            && !stream.offscreen
            && visible()
            && (!crate::motion::reduced() || intent.get() || stream.camera && camera_started.get())
            && stream.status == VideoEffectStatus::Ready
    });
    let enabled_producer = std::rc::Rc::new(std::cell::Cell::new(None::<Callback<bool>>));
    let on_drop = enabled_producer.clone();
    gui::on_cleanup(move || {
        if let Some(callback) = on_drop.take() {
            callback.call(false);
        }
    });
    let produce = move |on| {
        let next = input().on_produce;
        if let Some(old) = enabled_producer.replace(if on { next.clone() } else { None }) {
            if next.as_ref() != Some(&old) {
                old.call(false);
            }
        }
        if let Some(produce) = next {
            produce.call(on);
        }
    };
    let start = move || {
        let video = input();
        if video.camera {
            camera_started.set(true);
        }
        if let Some(start) = video.on_start {
            start.call(());
        }
    };
    let produce = std::rc::Rc::new(produce);
    let initial_produce = produce.clone();
    gui::component::on_mounted(move || {
        let video = gui::untrack(input);
        frame.set(video.frame.clone());
        if video.camera && video.auto_start && video.status == VideoEffectStatus::Idle {
            gui::untrack(start);
        }
        if let Some(notify) = video.on_status_change {
            notify.call(video.status);
        }
        gui::untrack(|| initial_produce(playing.get()));
    });
    gui::watch(
        move || input().status,
        move |status, _| {
            if let Some(notify) = input().on_status_change {
                notify.call(*status);
            }
        },
    );
    gui::watch(
        move || playing.get(),
        move |on, _| {
            if !*on {
                if let Some(id) = timer.get_untracked() {
                    clock::cancel(id);
                }
                timer.set(None);
                pending.set(None);
            } else {
                frame.set(input().frame);
            }
            produce(*on);
        },
    );
    gui::watch(
        move || input().frame,
        move |next, _| {
            if frame.with_untracked(Option::is_none) {
                frame.set(next.clone());
                return;
            }
            if !playing.get_untracked() {
                return;
            }
            pending.set(next.clone());
            if timer.get_untracked().is_none() {
                let gap = Duration::from_millis(1_000_u64.checked_div(u64::from(fps().clamp(1, 60))).unwrap_or(16));
                timer.set(Some(clock::after(gap, move || {
                    timer.set(None);
                    if playing.get_untracked() {
                        frame.set(pending.get_untracked());
                    }
                    pending.set(None);
                })));
            }
        },
    );
    let controls = row(8.0)
        .position(Position::Absolute)
        .bottom(6.0)
        .right(6.0)
        .child(show(
            move || pause_control() && input().status == VideoEffectStatus::Ready,
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named(name)
                    .child(text_bound(move || {
                        if playing.get() {
                            input().labels.pause
                        } else {
                            input().labels.play
                        }
                    }))
                    .on_click(move |_| {
                        if playing.get_untracked() {
                            paused.set(true);
                        } else {
                            intent.set(true);
                            paused.set(false);
                        }
                    })
            },
        ))
        .child(show(
            move || input().status != VideoEffectStatus::Ready,
            move || {
                row(6.0)
                    .max_width(290.0)
                    .aria_live(Live::Polite)
                    .child(div().role(Role::Status).child(text_bound(move || {
                        let input = input();
                        match input.status {
                            VideoEffectStatus::Idle | VideoEffectStatus::Ready => String::new(),
                            VideoEffectStatus::Requesting => input.labels.requesting,
                            VideoEffectStatus::Loading => input.labels.loading,
                            VideoEffectStatus::Denied => input.labels.denied,
                            VideoEffectStatus::Unavailable => input.labels.unavailable,
                            VideoEffectStatus::Error => input.labels.error,
                        }
                    })))
                    .child(show(
                        move || {
                            matches!(
                                input().status,
                                VideoEffectStatus::Idle
                                    | VideoEffectStatus::Denied
                                    | VideoEffectStatus::Unavailable
                                    | VideoEffectStatus::Error
                            ) && input().on_start.is_some()
                        },
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("video-effect-start")
                                .child(text_bound(move || {
                                    let input = input();
                                    if input.status == VideoEffectStatus::Idle {
                                        input.labels.camera
                                    } else {
                                        input.labels.retry
                                    }
                                }))
                                .on_click(move |_| gui::untrack(start))
                        },
                    ))
            },
        ));
    VideoView {
        frame,
        playing,
        controls,
    }
}

fn noise_threshold(x: u16, y: u16) -> f32 {
    const TILE: [u8; 36] = [
        5, 25, 2, 23, 11, 31, 19, 9, 33, 14, 28, 1, 3, 29, 12, 35, 7, 18, 24, 16, 0, 21, 32, 10, 8, 34, 27, 6, 17, 26,
        30, 13, 20, 15, 4, 22,
    ];
    let x = usize::from(x % 6);
    let y = usize::from(y % 6);
    (f32::from(TILE.get(y.saturating_mul(6).saturating_add(x)).copied().unwrap_or(0)) + 0.5) / 36.0
}

/// Inputs to [dither_video].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherVideoProps {
    /// video.
    pub video: VideoEffectInput,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// label.
    pub label: String,
    /// mirror.
    pub mirror: Option<bool>,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// width.
    pub width: f32,
    /// algorithm.
    pub algorithm: DitherAlgorithm,
    /// pixel size.
    pub pixel_size: f32,
    /// levels.
    pub levels: u8,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// threshold.
    pub threshold: f32,
    /// invert.
    pub invert: bool,
    /// fps.
    pub fps: u8,
}

impl Default for DitherVideoProps {
    fn default() -> Self {
        Self {
            video: Default::default(),
            paused: Default::default(),
            pause_control: true,
            label: Default::default(),
            mirror: Default::default(),
            aspect_ratio: 1.7777778,
            width: 360.0,
            algorithm: Default::default(),
            pixel_size: 2.0,
            levels: 2,
            ink: Default::default(),
            paper: Default::default(),
            contrast: 1.15,
            brightness: Default::default(),
            threshold: 0.5,
            invert: Default::default(),
            fps: 30,
        }
    }
}

impl DitherVideoProps {
    /// Set video.
    #[must_use]
    pub fn video(mut self, value: VideoEffectInput) -> Self {
        self.video = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set pause control.
    #[must_use]
    pub fn pause_control(mut self, value: bool) -> Self {
        self.pause_control = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set mirror.
    #[must_use]
    pub fn mirror(mut self, value: Option<bool>) -> Self {
        self.mirror = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: DitherAlgorithm) -> Self {
        self.algorithm = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }

    /// Set levels.
    #[must_use]
    pub fn levels(mut self, value: u8) -> Self {
        self.levels = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paper.
    #[must_use]
    pub fn paper(mut self, value: Option<Color>) -> Self {
        self.paper = value;
        self
    }

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }

    /// Set brightness.
    #[must_use]
    pub fn brightness(mut self, value: f32) -> Self {
        self.brightness = value;
        self
    }

    /// Set threshold.
    #[must_use]
    pub fn threshold(mut self, value: f32) -> Self {
        self.threshold = value;
        self
    }

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set fps.
    #[must_use]
    pub fn fps(mut self, value: u8) -> Self {
        self.fps = value;
        self
    }
}

/// Dither host-supplied video frames and present camera states.
pub fn dither_video<M>(props: impl IntoValue<DitherVideoProps, M>) -> Element {
    let props: Value<DitherVideoProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let view = video_view(
            move || data.with(|p| p.video.clone()),
            paused,
            move || data.with(|p| p.pause_control),
            move || data.with(|p| p.fps),
            "dither-video-pause",
        );
        let width = move || size(data.with(|p| p.width), 360.0);
        let height = move || width() / size(data.with(|p| p.aspect_ratio), 16.0 / 9.0);
        let frame = view.frame;
        picture("dither-video", move || data.with(|p| p.label.clone()))
            .width(width)
            .height(height)
            .overflow(Overflow::Hidden)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
            .child(show(
                move || frame.with(Option::is_some),
                move || {
                    canvas(move || {
                        frame.with(|frame| {
                            data.with(|p| {
                                let Some(frame) = frame else { return Vec::new() };
                                let fg = p.ink.unwrap_or_else(|| c.get().fg);
                                let bg = p.paper.unwrap_or_else(|| c.get().bg);
                                let bands = f32::from(p.levels.clamp(2, 8).saturating_sub(1));
                                let (cols, rows, dx, dy) = grid(width(), height(), None, p.pixel_size);
                                let mirrored = p.mirror.unwrap_or(p.video.camera);
                                raster_cells(frame, (cols, rows, dx, dy), |v, x, y| {
                                    let v = if mirrored {
                                        frame.cell(cols.saturating_sub(x).saturating_sub(1), y, cols, rows)
                                    } else {
                                        v
                                    };
                                    let t = match p.algorithm {
                                        DitherAlgorithm::Bayer2 => ordered(x, y, 2),
                                        DitherAlgorithm::Bayer4 => ordered(x, y, 4),
                                        DitherAlgorithm::Bayer8 => ordered(x, y, 8),
                                        DitherAlgorithm::BlueNoise => noise_threshold(x, y),
                                    };
                                    let luma =
                                        corrected(v, p.contrast, p.brightness + 0.5 - unit(p.threshold), p.invert);
                                    fg.mix_oklab(bg, ((luma * bands + t).floor() / bands).clamp(0.0, 1.0))
                                })
                            })
                        })
                    })
                    .width(width)
                    .height(height)
                    .aria_hidden(true)
                    .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                },
            ))
            .child(view.controls)
    })
    .into_element()
}
