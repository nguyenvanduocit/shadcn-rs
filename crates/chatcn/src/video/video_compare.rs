//! Synchronised takes with independent availability, a wipe divider and keyboard picks.
use super::parts::{
    ClipSource, Range, VideoSpan, action, animate, clamp, clock_text, col, local, narrow, panel, picture, quiet, range,
    row, status, title, toggle, unit,
};
use super::timecode::frame_to_seconds;
use crate::agents::parts::Latest;
use gui::Signal;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// Compare takes in a grid or with a wipe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoCompareLayout {
    /// The grid case.
    #[default]
    Grid,
    /// The split case.
    Split,
}
/// Each take's independent state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CompareTakeStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The rendering case.
    Rendering,
    /// The failed case.
    Failed,
}
/// One candidate take.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CompareVariant {
    /// Stable identifier.
    pub id: String,
    /// The source for this record.
    pub source: Option<ClipSource>,
    /// Display label.
    pub label: String,
    /// The meta for this record.
    pub meta: String,
    /// The status for this record.
    pub status: CompareTakeStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Error message, if any.
    pub error: Option<String>,
}

impl CompareVariant {
    setters!(id: String, source: Option<ClipSource>, label: String, meta: String, status: CompareTakeStatus, progress: Option<f64>, error: Option<String>);
}
/// Comparison surface labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoCompareLabels {
    /// Display title.
    pub title: String,
    /// The play for this record.
    pub play: String,
    /// The pause for this record.
    pub pause: String,
    /// The empty for this record.
    pub empty: String,
}
impl Default for VideoCompareLabels {
    fn default() -> Self {
        Self {
            title: "Compare takes".into(),
            play: "Play".into(),
            pause: "Pause".into(),
            empty: "Add at least two takes".into(),
        }
    }
}
impl VideoCompareLabels {
    setters!(title: String, play: String, pause: String, empty: String);
}
/// Inputs for [`video_compare`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoCompareProps {
    /// The variants for this configuration.
    pub variants: Vec<CompareVariant>,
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
    /// Initial loop when uncontrolled.
    pub default_loop: bool,
    /// The layout for this configuration.
    pub layout: VideoCompareLayout,
    /// The picked for this configuration.
    pub picked: Option<String>,
    /// Initial picked when uncontrolled.
    pub default_picked: Option<String>,
    /// Callback invoked for picked change.
    pub on_picked_change: Option<gui::Callback<Option<String>>>,
    /// Initial split when uncontrolled.
    pub default_split: f64,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The labels for this configuration.
    pub labels: VideoCompareLabels,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for VideoCompareProps {
    fn default() -> Self {
        Self {
            variants: Default::default(),
            time: Default::default(),
            default_time: Default::default(),
            on_time_change: Default::default(),
            playing: Default::default(),
            default_playing: Default::default(),
            on_playing_change: Default::default(),
            default_loop: true,
            layout: Default::default(),
            picked: Default::default(),
            default_picked: Default::default(),
            on_picked_change: Default::default(),
            default_split: 0.5,
            aspect_ratio: 16.0 / 9.0,
            labels: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl VideoCompareProps {
    setters!(variants: Vec<CompareVariant>, time: Option<f64>, default_time: f64, playing: Option<bool>, default_playing: bool, default_loop: bool, layout: VideoCompareLayout, picked: Option<String>, default_picked: Option<String>, default_split: f64, aspect_ratio: f64, labels: VideoCompareLabels, disabled: bool);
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
    pub fn on_picked_change(mut self, handler: impl Fn(Option<String>) + 'static) -> Self {
        self.on_picked_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the video compare.
pub fn video_compare<M>(props: impl IntoValue<VideoCompareProps, M>) -> Element {
    let props: Value<VideoCompareProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (picked, set_pick) = local(data.with_untracked(|p| p.default_picked.clone()), move || {
            data.with(|p| p.picked.clone().map(Some))
        });
        let (at, seek) = local(data.with_untracked(|p| p.default_time), move || data.with(|p| p.time));
        let (playing, set_play) = local(data.with_untracked(|p| p.default_playing), move || {
            data.with(|p| p.playing)
        });
        let rate = Signal::new(1.0_f64);
        let split = Signal::new(unit(data.with_untracked(|p| p.default_split)));
        let bounds = Signal::new(None::<VideoSpan>);
        let looped = Signal::new(data.with_untracked(|p| p.default_loop));
        let candidates = Computed::new(move || data.with(|p| p.variants.iter().take(4).cloned().collect::<Vec<_>>()));
        let blocked = move || data.with(|p| p.disabled);
        let ready = move || {
            candidates.with(|v| {
                v.iter()
                    .any(|t| t.status == CompareTakeStatus::Ready && t.source.is_some())
            })
        };
        let duration = move || {
            candidates.with(|v| {
                v.iter()
                    .filter(|t| t.status == CompareTakeStatus::Ready)
                    .filter_map(|t| t.source.as_ref())
                    .map(ClipSource::duration)
                    .fold(0.0, f64::max)
            })
        };
        let time = move || clamp(at(), 0.0, duration());
        let select = move |id: String| {
            if !gui::untrack(blocked)
                && candidates.with_untracked(|v| v.iter().any(|t| t.id == id && t.status == CompareTakeStatus::Ready))
            {
                set_pick(Some(id), latest.now(|p| p.on_picked_change.clone()));
            }
        };
        let seek_to = move |v| {
            seek(
                clamp(v, 0.0, gui::untrack(duration)),
                latest.now(|p| p.on_time_change.clone()),
            )
        };
        let play = move |v| set_play(v, latest.now(|p| p.on_playing_change.clone()));
        animate(
            move || playing() && !blocked() && ready(),
            move |dt| {
                let duration = gui::untrack(duration);
                let range = bounds
                    .get_untracked()
                    .unwrap_or(VideoSpan {
                        start: 0.0,
                        end: duration,
                    })
                    .bounded(duration);
                let mut next = gui::untrack(time) + dt * rate.get_untracked();
                if next > range.end || next < range.start {
                    if looped.get_untracked() && range.length() > 0.0 {
                        next = range.start + (next - range.start).rem_euclid(range.length());
                    } else {
                        next = clamp(next, range.start, range.end);
                        play(false);
                    }
                }
                seek_to(next);
            },
        );
        let split_layout =
            move || data.with(|p| p.layout == VideoCompareLayout::Split) && candidates.with(Vec::len) == 2;
        let height = move || narrow(310.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0));
        panel("video-compare")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .on_key_down(move |e| {
                if gui::untrack(blocked) {
                    return false;
                }
                if let Some(index) = e
                    .text
                    .as_deref()
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .filter(|i| *i < 4)
                {
                    if let Some(id) = candidates.with_untracked(|v| v.get(index).map(|t| t.id.clone())) {
                        select(id);
                    }
                    return true;
                }
                if e.is(gui::NamedKey::Space) {
                    if !e.repeat && gui::untrack(ready) {
                        play(!gui::untrack(playing));
                    }
                    return true;
                }
                match e.text.as_deref() {
                    Some("k" | "K") => play(!gui::untrack(playing)),
                    Some("j" | "J" | "l" | "L") => {
                        let sign = if matches!(e.text.as_deref(), Some("j" | "J")) {
                            -1.0
                        } else {
                            1.0
                        };
                        let old = rate.get_untracked();
                        rate.set(if old.signum() == sign && gui::untrack(playing) {
                            sign * (old.abs() * 2.0).min(8.0)
                        } else {
                            sign
                        });
                        play(true);
                    }
                    Some("," | ".") => {
                        let fps = candidates.with_untracked(|r| {
                            r.iter()
                                .filter_map(|t| t.source.as_ref())
                                .next()
                                .map(|s| s.fps)
                                .unwrap_or_default()
                        });
                        let delta = if e.text.as_deref() == Some(",") { -1.0 } else { 1.0 };
                        play(false);
                        seek_to(gui::untrack(time) + delta * frame_to_seconds(1, fps));
                    }
                    Some("i" | "I" | "o" | "O") => {
                        let t = gui::untrack(time);
                        let mut r = bounds.get_untracked().unwrap_or(VideoSpan {
                            start: 0.0,
                            end: gui::untrack(duration),
                        });
                        if matches!(e.text.as_deref(), Some("i" | "I")) {
                            r.start = t;
                            r.end = r.end.max(t);
                        } else {
                            r.end = t;
                            r.start = r.start.min(t);
                        }
                        bounds.set(Some(r));
                    }
                    _ => return false,
                }
                true
            })
            .child(show(
                move || candidates.with(Vec::len) < 2,
                move || status(move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(show(split_layout, move || {
                let first = move || candidates.with(|v| v.first().cloned().unwrap_or_default());
                let second = move || candidates.with(|v| v.get(1).cloned().unwrap_or_default());
                col(5.0)
                    .child(
                        gui::div()
                            .position(Position::Relative)
                            .overflow(Overflow::Hidden)
                            .child(picture(move || frame(&first(), time()), move || first().label, height))
                            .child(
                                gui::div()
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(0.0)
                                    .width(move || pct(narrow(split.get() * 100.0)))
                                    .height(height)
                                    .overflow(Overflow::Hidden)
                                    .child(
                                        picture(move || frame(&second(), time()), move || second().label, height)
                                            .width(move || pct(narrow(100.0 / split.get().max(0.001)))),
                                    ),
                            )
                            .child(
                                gui::div()
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .height(height)
                                    .left(move || pct(narrow(split.get() * 100.0)))
                                    .width(2.0)
                                    .background(move || c.get().accent)
                                    .aria_hidden(true),
                            ),
                    )
                    .child(range(
                        "video-compare-divider",
                        || "Split divider".into(),
                        move || split.get(),
                        || Range {
                            min: 0.0,
                            max: 1.0,
                            step: 0.02,
                            shift: 0.1,
                            page: 0.25,
                        },
                        move || format!("{:.0}% of the frame", split.get() * 100.0),
                        blocked,
                        move |v| split.set(unit(v)),
                    ))
            }))
            .child(row(7.0).child(super::parts::keyed(
                move || candidates.get(),
                |t| t.id.clone(),
                move |take| {
                    let id = take.key();
                    col(5.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .child(show(
                            move || !split_layout(),
                            move || picture(move || frame(&take.item(), time()), move || take.item().label, height),
                        ))
                        .child(title(move || take.item().label))
                        .child(quiet(c, move || take.item().meta))
                        .child(status(move || {
                            let t = take.item();
                            match t.status {
                                CompareTakeStatus::Ready => String::new(),
                                CompareTakeStatus::Rendering => t.progress.map_or_else(
                                    || "Rendering".into(),
                                    |p| format!("Rendering · {:.0}%", unit(p) * 100.0),
                                ),
                                CompareTakeStatus::Failed => t.error.unwrap_or_else(|| "Take failed".into()),
                            }
                        }))
                        .child(toggle(
                            action(
                                "video-compare-pick",
                                move || format!("Pick {}", take.item().label),
                                move || blocked() || take.item().status != CompareTakeStatus::Ready,
                                move || select(take.key()),
                            ),
                            move || picked().as_ref() == Some(&id),
                        ))
                },
            )))
            .child(range(
                "video-compare-seek",
                || "Shared playhead".into(),
                time,
                move || Range::time(duration(), 1.0 / 24.0),
                move || clock_text(time()),
                move || blocked() || !ready(),
                seek_to,
            ))
            .child(
                row(5.0)
                    .child(action(
                        "video-compare-play",
                        move || {
                            data.with(|p| {
                                if playing() {
                                    p.labels.pause.clone()
                                } else {
                                    p.labels.play.clone()
                                }
                            })
                        },
                        move || blocked() || !ready(),
                        move || play(!gui::untrack(playing)),
                    ))
                    .child(toggle(
                        action(
                            "video-compare-loop",
                            || "Loop".into(),
                            blocked,
                            move || looped.set(!looped.get_untracked()),
                        ),
                        move || looped.get(),
                    )),
            )
            .child(status(move || {
                picked()
                    .and_then(|id| {
                        candidates.with(|v| v.iter().find(|t| t.id == id).map(|t| format!("Picked {}", t.label)))
                    })
                    .unwrap_or_default()
            }))
    })
    .into_element()
}

fn frame(take: &CompareVariant, time: f64) -> Option<gui::ImageSource> {
    if take.status != CompareTakeStatus::Ready {
        return None;
    }
    take.source.as_ref().and_then(|s| s.frame_at(time))
}
