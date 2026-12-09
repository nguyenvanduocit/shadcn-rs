//! Frame-snapped seeking with stills, cue markers and hover sampling.
use super::parts::{
    ClipSource, Range, VideoFrame, VideoMarker, VideoSpan, clamp, clock_text, col, local, narrow, panel, picture,
    positive, range, ratio, row, status,
};
use super::timecode::{FrameRate, frame_to_seconds, seconds_to_frame, to_timecode};
use crate::agents::parts::Latest;
use gui::Signal;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// Film strip or compact bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrubberVariant {
    /// The strip case.
    #[default]
    Strip,
    /// The bar case.
    Bar,
}
/// The host's availability of frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrubberStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The loading case.
    Loading,
    /// The error case.
    Error,
}
/// Format for a time readout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoTimeFormat {
    /// The timecode case.
    #[default]
    Timecode,
    /// The clock case.
    Clock,
    /// The frames case.
    Frames,
}
/// Inputs for [`frame_scrubber`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FrameScrubberProps {
    /// The duration for this configuration.
    pub duration: f64,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// The value for this configuration.
    pub value: Option<f64>,
    /// Initial value when uncontrolled.
    pub default_value: f64,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<f64>>,
    /// The variant for this configuration.
    pub variant: ScrubberVariant,
    /// The source for this configuration.
    pub source: Option<ClipSource>,
    /// The thumbnails for this configuration.
    pub thumbnails: Vec<VideoFrame>,
    /// The count for this configuration.
    pub count: u16,
    /// The range for this configuration.
    pub range: Option<VideoSpan>,
    /// The markers for this configuration.
    pub markers: Vec<VideoMarker>,
    /// The status for this configuration.
    pub status: ScrubberStatus,
    /// The preview for this configuration.
    pub preview: bool,
    /// The format for this configuration.
    pub format: VideoTimeFormat,
    /// Display label.
    pub label: String,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for FrameScrubberProps {
    fn default() -> Self {
        Self {
            duration: Default::default(),
            fps: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            variant: Default::default(),
            source: Default::default(),
            thumbnails: Default::default(),
            count: 12,
            range: Default::default(),
            markers: Default::default(),
            status: Default::default(),
            preview: true,
            format: Default::default(),
            label: "Frame scrubber".into(),
            disabled: Default::default(),
        }
    }
}
impl FrameScrubberProps {
    setters!(duration: f64, fps: FrameRate, value: Option<f64>, default_value: f64, variant: ScrubberVariant, source: Option<ClipSource>, thumbnails: Vec<VideoFrame>, count: u16, range: Option<VideoSpan>, markers: Vec<VideoMarker>, status: ScrubberStatus, preview: bool, format: VideoTimeFormat, label: String, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the frame scrubber.
pub fn frame_scrubber<M>(props: impl IntoValue<FrameScrubberProps, M>) -> Element {
    let props: Value<FrameScrubberProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let (read, set) = local(data.with_untracked(|p| p.default_value), move || data.with(|p| p.value));
        let duration = move || {
            data.with(|p| {
                if p.duration > 0.0 {
                    positive(p.duration)
                } else {
                    p.source.as_ref().map_or(0.0, ClipSource::duration)
                }
            })
        };
        let fps = move || data.with(|p| p.fps);
        let at = move || snapped(read(), duration(), fps());
        let disabled = move || data.with(|p| p.disabled || p.status != ScrubberStatus::Ready) || duration() == 0.0;
        let seek = move |time| {
            if !gui::untrack(disabled) {
                set(
                    gui::untrack(|| snapped(time, duration(), fps())),
                    latest.now(|p| p.on_value_change.clone()),
                );
            }
        };
        let hover = Signal::new(None::<f64>);
        let c = crate::use_chatcn();
        let frames = Computed::new(move || {
            let mut frames = data.with(|p| p.thumbnails.clone());
            frames.retain(|f| f.at.is_finite());
            frames.sort_by(|a, b| a.at.total_cmp(&b.at));
            frames
        });
        let thumbnail = move |time| {
            frames
                .with(|frames| nearest(frames, time))
                .or_else(|| data.with(|p| p.source.as_ref().and_then(|source| source.frame_at(time))))
        };
        let strip = move || {
            row(2.0).height(55.0).child(each(
                move || (0..data.with(|p| p.count.min(60))).collect::<Vec<_>>(),
                |i| *i,
                move |slot| {
                    let i = slot.key();
                    let time = move || duration() * f64::from(i) / f64::from(data.with(|p| p.count.clamp(1, 60)));
                    picture(move || thumbnail(time()), || "Film frame".into(), || 55.0)
                        .aria_hidden(true)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                },
            ))
        };
        panel("frame-scrubber")
            .child(show(move || data.with(|p| p.variant == ScrubberVariant::Strip), strip))
            .child(
                gui::div()
                    .position(Position::Relative)
                    .on_pointer_move(move |e| {
                        if e.bounds.width > 0.0 {
                            hover.set(Some(gui::untrack(|| {
                                snapped(
                                    duration() * ratio(f64::from(e.x - e.bounds.x), f64::from(e.bounds.width)),
                                    duration(),
                                    fps(),
                                )
                            })));
                        }
                    })
                    .on_hover(move |inside| {
                        if !inside {
                            hover.set(None);
                        }
                    })
                    .child(range(
                        "frame-scrubber-seek",
                        move || data.with(|p| p.label.clone()),
                        at,
                        move || Range::time(duration(), frame_to_seconds(1, fps())),
                        move || format!("{} · frame {}", clock_text(at()), seconds_to_frame(at(), fps())),
                        disabled,
                        seek,
                    ))
                    .child(show(
                        move || data.with(|p| p.range.is_some()) && duration() > 0.0,
                        move || {
                            gui::div()
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .top(1.0)
                                .height(2.0)
                                .pass_through_all(true)
                                .left(move || {
                                    pct(narrow(
                                        ratio(
                                            data.with(|p| p.range.unwrap_or_default().bounded(duration()).start),
                                            duration(),
                                        ) * 100.0,
                                    ))
                                })
                                .width(move || {
                                    pct(narrow(
                                        ratio(
                                            data.with(|p| p.range.unwrap_or_default().bounded(duration()).length()),
                                            duration(),
                                        ) * 100.0,
                                    ))
                                })
                                .background(move || c.get().accent)
                        },
                    ))
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .top(1.0)
                            .left(0.0)
                            .width(pct(100.0))
                            .height(3.0)
                            .pass_through_all(true)
                            .child(super::parts::keyed(
                                move || data.with(|p| p.markers.clone()),
                                |m| m.id.clone(),
                                move |m| {
                                    gui::div()
                                        .position(Position::Absolute)
                                        .left(move || pct(narrow(ratio(m.item().at, duration()) * 100.0)))
                                        .width(2.0)
                                        .height(5.0)
                                        .background(move || c.get().fg_muted)
                                        .aria_label(move || Some(m.item().label))
                                },
                            )),
                    ),
            )
            .child(
                gui::text_bound(move || display_time(at(), fps(), data.with(|p| p.format)))
                    .named("frame-scrubber-readout")
                    .font_family(c.mono()),
            )
            .child(show(
                move || data.with(|p| p.preview) && hover.with(Option::is_some),
                move || {
                    let time = move || hover.get().unwrap_or_default();
                    col(3.0)
                        .named("frame-scrubber-preview")
                        .width(150.0)
                        .aria_hidden(true)
                        .child(picture(move || thumbnail(time()), || "Preview".into(), || 84.0))
                        .child(gui::text_bound(move || {
                            display_time(time(), fps(), data.with(|p| p.format))
                        }))
                },
            ))
            .child(show(
                move || data.with(|p| p.status != ScrubberStatus::Ready),
                move || {
                    status(move || {
                        data.with(|p| {
                            match p.status {
                                ScrubberStatus::Loading => "Loading frames",
                                ScrubberStatus::Error => "Frames could not be loaded",
                                ScrubberStatus::Ready => "",
                            }
                            .into()
                        })
                    })
                },
            ))
    })
    .into_element()
}

/// Provide snapped handling for frame scrubber props.
pub(super) fn snapped(at: f64, duration: f64, fps: FrameRate) -> f64 {
    let last = seconds_to_frame(positive(duration), fps);
    let limit = if frame_to_seconds(last, fps) > duration {
        last.saturating_sub(1)
    } else {
        last
    };
    frame_to_seconds(seconds_to_frame(clamp(at, 0.0, duration), fps).min(limit), fps)
}
/// Provide display time handling for frame scrubber props.
pub(super) fn display_time(at: f64, fps: FrameRate, format: VideoTimeFormat) -> String {
    match format {
        VideoTimeFormat::Timecode => to_timecode(seconds_to_frame(at, fps), fps, false),
        VideoTimeFormat::Clock => clock_text(at),
        VideoTimeFormat::Frames => format!("Frame {}", seconds_to_frame(at, fps)),
    }
}
fn nearest(frames: &[VideoFrame], at: f64) -> Option<gui::ImageSource> {
    let next = frames.partition_point(|f| f.at < at);
    let before = next.checked_sub(1).and_then(|i| frames.get(i));
    before
        .into_iter()
        .chain(frames.get(next))
        .min_by(|a, b| (a.at - at).abs().total_cmp(&(b.at - at).abs()))
        .map(|frame| frame.image.clone())
}
