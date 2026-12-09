//! A track editor with frame-aligned trims, reversible drags and typed edit operations.
use super::parts::{
    Range, VideoMarker, VideoSpan, action, animate, clamp, clock_text, col, local, narrow, panel, picture, positive,
    quiet, range, ratio, row, status, title, toggle, windowed,
};
use super::timecode::{FrameRate, frame_to_seconds, seconds_to_frame};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, NamedKey, Signal};
/// The media a track can hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimelineTrackKind {
    /// The video case.
    #[default]
    Video,
    /// The audio case.
    Audio,
}
/// An editable or locked timeline track.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TimelineTrack {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// The kind for this record.
    pub kind: TimelineTrackKind,
    /// The locked for this record.
    pub locked: bool,
}

impl TimelineTrack {
    setters!(id: String, label: String, kind: TimelineTrackKind, locked: bool);
}
/// A clip span and its source offset.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TimelineClip {
    /// Stable identifier.
    pub id: String,
    /// The track id for this record.
    pub track_id: String,
    /// Display label.
    pub label: String,
    /// The span for this record.
    pub span: VideoSpan,
    /// The source in for this record.
    pub source_in: f64,
    /// The source duration for this record.
    pub source_duration: Option<f64>,
    /// The thumbnail for this record.
    pub thumbnail: Option<gui::ImageSource>,
    /// The peaks for this record.
    pub peaks: Vec<f32>,
}

impl TimelineClip {
    setters!(id: String, track_id: String, label: String, span: VideoSpan, source_in: f64, source_duration: Option<f64>, thumbnail: Option<gui::ImageSource>, peaks: Vec<f32>);
}
/// Timeline labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ClipTimelineLabels {
    /// Display title.
    pub title: String,
    /// The empty for this record.
    pub empty: String,
    /// The snap for this record.
    pub snap: String,
}
impl Default for ClipTimelineLabels {
    fn default() -> Self {
        Self {
            title: "Clip timeline".into(),
            empty: "No clips".into(),
            snap: "Snap to edges".into(),
        }
    }
}
impl ClipTimelineLabels {
    setters!(title: String, empty: String, snap: String);
}
#[derive(Clone, Debug)]
enum Edit {
    Move(f64),
    Head(f64),
    Tail(f64),
    Track(bool),
    Delete,
    Split,
}

/// Inputs for [`clip_timeline`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ClipTimelineProps {
    /// The tracks for this configuration.
    pub tracks: Vec<TimelineTrack>,
    /// The clips for this configuration.
    pub clips: Option<Vec<TimelineClip>>,
    /// Initial clips when uncontrolled.
    pub default_clips: Vec<TimelineClip>,
    /// Callback invoked for clips change.
    pub on_clips_change: Option<gui::Callback<Vec<TimelineClip>>>,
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
    /// The selected for this configuration.
    pub selected: Option<String>,
    /// Initial selected when uncontrolled.
    pub default_selected: Option<String>,
    /// Callback invoked for selected change.
    pub on_selected_change: Option<gui::Callback<Option<String>>>,
    /// The snap for this configuration.
    pub snap: Option<bool>,
    /// Initial snap when uncontrolled.
    pub default_snap: bool,
    /// Callback invoked for snap change.
    pub on_snap_change: Option<gui::Callback<bool>>,
    /// The zoom for this configuration.
    pub zoom: Option<f64>,
    /// Initial zoom when uncontrolled.
    pub default_zoom: f64,
    /// Callback invoked for zoom change.
    pub on_zoom_change: Option<gui::Callback<f64>>,
    /// The markers for this configuration.
    pub markers: Vec<VideoMarker>,
    /// The min length for this configuration.
    pub min_length: f64,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// Callback invoked for clip open.
    pub on_clip_open: Option<gui::Callback<String>>,
    /// The create id for this configuration.
    pub create_id: Option<gui::Callback<(), String>>,
    /// The labels for this configuration.
    pub labels: ClipTimelineLabels,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for ClipTimelineProps {
    fn default() -> Self {
        Self {
            tracks: Default::default(),
            clips: Default::default(),
            default_clips: Default::default(),
            on_clips_change: Default::default(),
            time: Default::default(),
            default_time: Default::default(),
            on_time_change: Default::default(),
            playing: Default::default(),
            default_playing: Default::default(),
            on_playing_change: Default::default(),
            selected: Default::default(),
            default_selected: Default::default(),
            on_selected_change: Default::default(),
            snap: Default::default(),
            default_snap: true,
            on_snap_change: Default::default(),
            zoom: Default::default(),
            default_zoom: 1.0,
            on_zoom_change: Default::default(),
            markers: Default::default(),
            min_length: 0.1,
            fps: Default::default(),
            on_clip_open: Default::default(),
            create_id: Default::default(),
            labels: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl ClipTimelineProps {
    setters!(tracks: Vec<TimelineTrack>, clips: Option<Vec<TimelineClip>>, default_clips: Vec<TimelineClip>, time: Option<f64>, default_time: f64, playing: Option<bool>, default_playing: bool, selected: Option<String>, default_selected: Option<String>, snap: Option<bool>, default_snap: bool, zoom: Option<f64>, default_zoom: f64, markers: Vec<VideoMarker>, min_length: f64, fps: FrameRate, create_id: Option<gui::Callback<(),String>>, labels: ClipTimelineLabels, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_clips_change(mut self, handler: impl Fn(Vec<TimelineClip>) + 'static) -> Self {
        self.on_clips_change = Some(gui::Callback::new(handler));
        self
    }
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
    pub fn on_selected_change(mut self, handler: impl Fn(Option<String>) + 'static) -> Self {
        self.on_selected_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_snap_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_snap_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_zoom_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_zoom_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_clip_open(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_clip_open = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the clip timeline.
pub fn clip_timeline<M>(props: impl IntoValue<ClipTimelineProps, M>) -> Element {
    let props: Value<ClipTimelineProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (clips, set_clips) = local(data.with_untracked(|p| p.default_clips.clone()), move || {
            data.with(|p| p.clips.clone())
        });
        let (time, set_time) = local(data.with_untracked(|p| p.default_time), move || data.with(|p| p.time));
        let (playing, set_play) = local(data.with_untracked(|p| p.default_playing), move || {
            data.with(|p| p.playing)
        });
        let (selected, set_selected) = local(data.with_untracked(|p| p.default_selected.clone()), move || {
            data.with(|p| p.selected.clone().map(Some))
        });
        let (zoom, set_zoom) = local(data.with_untracked(|p| p.default_zoom), move || data.with(|p| p.zoom));
        let (snap, set_snap) = local(data.with_untracked(|p| p.default_snap), move || data.with(|p| p.snap));
        let rows = Computed::new(clips);
        let tracks = Computed::new(move || data.with(|p| p.tracks.clone()));
        let max = move || rows.with(|v| v.iter().map(|c| positive(c.span.end)).fold(0.0, f64::max));
        let read = move || clamp(time(), 0.0, max());
        let fps = move || data.with(|p| p.fps);
        let block = move || data.with(|p| p.disabled);
        let span = move || max().max(10.0) / clamp(zoom(), 0.25, 8.0);
        let tell = Signal::new(String::new());
        let seek = move |v| {
            set_time(
                gui::untrack(|| super::frame_scrubber::snapped(v, max(), fps())),
                latest.now(|p| p.on_time_change.clone()),
            )
        };
        let choose = move |id| set_selected(id, latest.now(|p| p.on_selected_change.clone()));
        let active = move || playing() && !block() && max() > 0.0;
        animate(active, move |dt| {
            let next = gui::untrack(read) + dt;
            let end = gui::untrack(max);
            set_time(next.min(end), latest.now(|p| p.on_time_change.clone()));
            if next >= end {
                set_play(false, latest.now(|p| p.on_playing_change.clone()));
            }
        });
        let change = move |id: String, op: Edit| {
            if gui::untrack(block) {
                return;
            }
            let mut clips = rows.get_untracked();
            let tracks = tracks.get_untracked();
            let playhead = gui::untrack(read);
            let (fps, min, markers) = latest.now(|p| (p.fps, p.min_length, p.markers.clone()));
            let frame = frame_to_seconds(1, fps);
            let min = positive(min).max(frame);
            let snap_to = gui::untrack(snap);
            let stitch = |v: f64| {
                let raw = frame_to_seconds(seconds_to_frame(v, fps), fps);
                if !snap_to {
                    return raw;
                }
                std::iter::once(playhead)
                    .chain(markers.iter().map(|m| m.at))
                    .chain(
                        clips
                            .iter()
                            .filter(|r| r.id != id)
                            .flat_map(|r| [r.span.start, r.span.end]),
                    )
                    .filter(|t| t.is_finite() && (*t - raw).abs() <= frame * 2.0)
                    .min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs()))
                    .map_or(raw, |t| frame_to_seconds(seconds_to_frame(t, fps), fps))
            };
            let Some(index) = clips.iter().position(|r| r.id == id) else {
                return;
            };
            let Some(mut clip) = clips.get(index).cloned() else {
                return;
            };
            let Some(track) = tracks.iter().find(|t| t.id == clip.track_id && !t.locked) else {
                return;
            };
            let label = clip.label.clone();
            let target = match op {
                Edit::Move(start) => {
                    let length = clip.span.length().max(min);
                    let start = stitch(start).max(0.0);
                    clip.span = VideoSpan {
                        start,
                        end: start + length,
                    };
                    "Moved"
                }
                Edit::Head(at) => {
                    if clip.span.length() < min {
                        return;
                    }
                    let start = clamp(
                        stitch(at),
                        (clip.span.start - positive(clip.source_in)).max(0.0),
                        clip.span.end - min,
                    );
                    clip.source_in = positive(clip.source_in + start - clip.span.start);
                    clip.span.start = start;
                    "Trimmed"
                }
                Edit::Tail(at) => {
                    if clip.span.length() < min {
                        return;
                    }
                    let max = clip
                        .source_duration
                        .map_or(f64::MAX, |d| clip.span.start + positive(d - clip.source_in));
                    clip.span.end = clamp(stitch(at), clip.span.start + min, max);
                    "Trimmed"
                }
                Edit::Track(next) => {
                    let rows = tracks.iter().filter(|t| t.kind == track.kind).collect::<Vec<_>>();
                    let Some(old) = rows.iter().position(|t| t.id == track.id) else {
                        return;
                    };
                    let found = if next {
                        rows.iter().skip(old.saturating_add(1)).find(|t| !t.locked)
                    } else {
                        rows.iter().take(old).rev().find(|t| !t.locked)
                    };
                    let Some(new) = found else {
                        return;
                    };
                    clip.track_id = new.id.clone();
                    "Moved track"
                }
                Edit::Delete => {
                    clips.remove(index);
                    set_clips(clips, latest.now(|p| p.on_clips_change.clone()));
                    if gui::untrack(selected).as_ref() == Some(&id) {
                        choose(None);
                    }
                    tell.set(format!("Deleted {label}"));
                    return;
                }
                Edit::Split => {
                    let cut = frame_to_seconds(seconds_to_frame(playhead, fps), fps);
                    if cut < clip.span.start + min || cut > clip.span.end - min {
                        return;
                    }
                    let generated = latest.now(|p| p.create_id.as_ref().and_then(|f| f.call(())));
                    let Some(id) = generated
                        .filter(|id| !id.is_empty() && !clips.iter().any(|c| &c.id == id))
                        .or_else(|| {
                            (1..=clips.len().saturating_add(1))
                                .map(|i| format!("{}-split-{i}", clip.id))
                                .find(|id| !clips.iter().any(|c| &c.id == id))
                        })
                    else {
                        return;
                    };
                    let tail = clip
                        .clone()
                        .id(id)
                        .span(VideoSpan {
                            start: cut,
                            end: clip.span.end,
                        })
                        .source_in(clip.source_in + cut - clip.span.start);
                    clip.span.end = cut;
                    clips.insert(index.saturating_add(1), tail);
                    "Split"
                }
            };
            if let Some(row) = clips.get_mut(index) {
                *row = clip;
            }
            set_clips(clips, latest.now(|p| p.on_clips_change.clone()));
            tell.set(format!("{target} {label}"));
        };
        panel("clip-timeline")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .on_key_down(move |e| {
                if gui::untrack(block) {
                    return false;
                }
                match e.text.as_deref() {
                    Some("b" | "B") if e.modifiers.command || e.modifiers.control => {
                        if let Some(id) = gui::untrack(selected) {
                            change(id, Edit::Split);
                        }
                    }
                    Some("n" | "N") => set_snap(!gui::untrack(snap), latest.now(|p| p.on_snap_change.clone())),
                    Some("+" | "=") => set_zoom(
                        clamp(gui::untrack(zoom) * 1.25, 0.25, 8.0),
                        latest.now(|p| p.on_zoom_change.clone()),
                    ),
                    Some("-") => set_zoom(
                        clamp(gui::untrack(zoom) / 1.25, 0.25, 8.0),
                        latest.now(|p| p.on_zoom_change.clone()),
                    ),
                    _ => return false,
                }
                true
            })
            .child(
                row(7.0)
                    .child(action(
                        "clip-timeline-play",
                        move || if playing() { "Pause".into() } else { "Play".into() },
                        block,
                        move || set_play(!gui::untrack(playing), latest.now(|p| p.on_playing_change.clone())),
                    ))
                    .child(toggle(
                        action(
                            "clip-timeline-snap",
                            move || data.with(|p| p.labels.snap.clone()),
                            block,
                            move || set_snap(!gui::untrack(snap), latest.now(|p| p.on_snap_change.clone())),
                        ),
                        snap,
                    ))
                    .child(quiet(c, move || {
                        format!("{} · {:.2}× zoom", clock_text(read()), zoom())
                    })),
            )
            .child(range(
                "clip-timeline-ruler",
                || "Timeline playhead".into(),
                read,
                move || Range::time(max(), frame_to_seconds(1, fps())),
                move || clock_text(read()),
                block,
                seek,
            ))
            .child(status(move || tell.get()))
            .child(show(
                move || rows.with(Vec::is_empty),
                move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(windowed(
                72.0,
                430.0,
                tracks,
                |t| t.id.clone(),
                move |track| {
                    col(5.0)
                        .child(title(move || {
                            track.with(|t| format!("{}{}", t.label, if t.locked { " · Locked" } else { "" }))
                        }))
                        .child(
                            gui::div()
                                .position(Position::Relative)
                                .height(44.0)
                                .overflow(Overflow::Hidden)
                                .background(move || c.get().inset)
                                .child(super::parts::keyed(
                                    move || {
                                        track.with(|t| {
                                            rows.with(|r| {
                                                r.iter().filter(|r| r.track_id == t.id).cloned().collect::<Vec<_>>()
                                            })
                                        })
                                    },
                                    |x| x.id.clone(),
                                    move |clip| {
                                        let read_clip = move || clip.item();
                                        let current = move || selected().as_ref() == Some(&clip.key());
                                        let blocked = move || block() || track.with(|t| t.locked);
                                        let anchor = Signal::new(None::<(f32, f64)>);
                                        let drag = move |head: Option<bool>, e: &gui::DragEvent| {
                                            if e.phase == DragPhase::Cancel {
                                                anchor.set(None);
                                                return;
                                            }
                                            if gui::untrack(blocked)
                                                || (head.is_none() && e.phase == DragPhase::Start && e.on_control)
                                            {
                                                return;
                                            }
                                            if e.phase == DragPhase::Start {
                                                let at = gui::untrack(read_clip).span;
                                                anchor.set(Some((
                                                    e.x,
                                                    if head == Some(false) { at.end } else { at.start },
                                                )));
                                                return;
                                            }
                                            let Some((x, start)) = anchor.get_untracked() else {
                                                return;
                                            };
                                            let dx = e.x - x;
                                            if dx.abs() <= primitives::carousel::CLICK_SLOP {
                                                if e.phase == DragPhase::End {
                                                    anchor.set(None);
                                                }
                                                return;
                                            }
                                            if e.phase == DragPhase::Move {
                                                gui::interact::claim_press();
                                            }
                                            if e.phase == DragPhase::End {
                                                anchor.set(None);
                                                let len = gui::untrack(span);
                                                let pixels = e.bounds.width.max(1.0);
                                                let clip_span = gui::untrack(read_clip).span;
                                                let scale = if head.is_some() {
                                                    len / 100.0
                                                } else {
                                                    clip_span.length().max(0.1)
                                                };
                                                let value = start + f64::from(dx / pixels) * scale;
                                                change(
                                                    clip.key(),
                                                    match head {
                                                        None => Edit::Move(value),
                                                        Some(true) => Edit::Head(value),
                                                        Some(false) => Edit::Tail(value),
                                                    },
                                                );
                                            }
                                        };
                                        toggle(
                                            action(
                                                "clip-timeline-clip",
                                                move || read_clip().label,
                                                blocked,
                                                move || choose(Some(clip.key())),
                                            ),
                                            current,
                                        )
                                        .position(Position::Absolute)
                                        .left(move || pct(narrow(ratio(read_clip().span.start, span()) * 100.0)))
                                        .width(move || pct(narrow(ratio(read_clip().span.length(), span()) * 100.0)))
                                        .height(40.0)
                                        .min_width(32.0)
                                        .aria_label(move || {
                                            Some({
                                                let r = read_clip();
                                                format!(
                                                    "{}, {:.2} to {:.2} seconds, {:.2} long, {}",
                                                    r.label,
                                                    r.span.start,
                                                    r.span.end,
                                                    r.span.length(),
                                                    track.with(|t| t.label.clone())
                                                )
                                            })
                                        })
                                        .on_key_down(move |e| {
                                            if gui::untrack(blocked) {
                                                return false;
                                            }
                                            let clip = gui::untrack(read_clip);
                                            if e.is(NamedKey::Enter) {
                                                if let Some(f) = latest.now(|p| p.on_clip_open.clone()) {
                                                    f.call(clip.id);
                                                }
                                                return true;
                                            }
                                            let delta = if e.modifiers.shift {
                                                1.0
                                            } else {
                                                frame_to_seconds(1, gui::untrack(fps))
                                            };
                                            let op = match e.key {
                                                gui::Key::Named(NamedKey::ArrowUp) => Edit::Track(false),
                                                gui::Key::Named(NamedKey::ArrowDown) => Edit::Track(true),
                                                gui::Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) => {
                                                    let d = if e.is(NamedKey::ArrowLeft) { -delta } else { delta };
                                                    if e.modifiers.alt {
                                                        if e.modifiers.shift {
                                                            Edit::Head(clip.span.start + d)
                                                        } else {
                                                            Edit::Tail(clip.span.end + d)
                                                        }
                                                    } else {
                                                        Edit::Move(clip.span.start + d)
                                                    }
                                                }
                                                gui::Key::Named(NamedKey::Delete | NamedKey::Backspace) => Edit::Delete,
                                                _ => match e.text.as_deref() {
                                                    Some("[") => Edit::Head(gui::untrack(read)),
                                                    Some("]") => Edit::Tail(gui::untrack(read)),
                                                    _ => return false,
                                                },
                                            };
                                            change(clip.id, op);
                                            true
                                        })
                                        .on_drag(move |e| drag(None, e))
                                        .child(show(
                                            move || read_clip().thumbnail.is_some(),
                                            move || {
                                                picture(move || read_clip().thumbnail, || "Clip frame".into(), || 26.0)
                                                    .width(29.0)
                                                    .aria_hidden(true)
                                            },
                                        ))
                                        .children([true, false].map(|head| {
                                            gui::div()
                                                .position(Position::Absolute)
                                                .when(head, |handle| handle.left(0.0))
                                                .when(!head, |handle| handle.right(0.0))
                                                .height(40.0)
                                                .width(6.0)
                                                .aria_hidden(true)
                                                .background(move || c.get().fill_active)
                                                .on_drag(move |e| drag(Some(head), e))
                                        }))
                                    },
                                )),
                        )
                },
            ))
    })
    .into_element()
}
