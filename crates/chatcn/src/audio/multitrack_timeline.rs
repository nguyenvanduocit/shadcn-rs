//! Arrange, trim and audition clips across tracks.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, keyed, panel, row, time, use_chatcn, window};
use gui::{Bind, Callback, DragPhase, Live, NamedKey, Signal, div, text_bound};

/// A timeline lane.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineTrack {
    /// Stable track id.
    pub id: String,
    /// Track label.
    pub name: String,
}
/// One playable segment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineClip {
    /// Stable clip id.
    pub id: String,
    /// Track id.
    pub track: String,
    /// Timeline start in seconds.
    pub start: f32,
    /// Visible duration in seconds.
    pub duration: f32,
    /// Start in the underlying recording.
    pub offset: f32,
    /// Clip label.
    pub name: String,
    /// Waveform peaks.
    pub peaks: Vec<f32>,
    /// Host audio identifier.
    pub source: String,
}
/// Grid resolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineGrid {
    /// Four beats.
    Bar,
    /// One beat.
    #[default]
    Beat,
    /// One half beat.
    HalfBeat,
}
impl TimelineGrid {
    fn seconds(self, bpm: f32) -> f32 {
        let beat = 60.0 / if bpm.is_finite() && bpm > 0.0 { bpm } else { 120.0 };
        match self {
            Self::Bar => beat * 4.0,
            Self::Beat => beat,
            Self::HalfBeat => beat / 2.0,
        }
    }
}
/// Timeline loop in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimelineLoop {
    /// Start boundary.
    pub start: f32,
    /// End boundary.
    pub end: f32,
}
fn snap_to(value: f32, step: f32, snap: bool) -> f32 {
    if !value.is_finite() {
        0.0
    } else if snap && step.is_finite() && step > 0.0 {
        (value / step).round().mul_add(step, 0.0).max(0.0)
    } else {
        value.max(0.0)
    }
}

/// Inputs to [multitrack_timeline].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MultitrackTimelineProps {
    /// tracks.
    pub tracks: Vec<TimelineTrack>,
    /// clips.
    pub clips: Bind<Vec<TimelineClip>>,
    /// bpm.
    pub bpm: f32,
    /// length.
    pub length: Option<f32>,
    /// zoom.
    pub zoom: Bind<f32>,
    /// zoom range.
    pub zoom_range: (f32, f32),
    /// snap.
    pub snap: Bind<bool>,
    /// grid.
    pub grid: Bind<TimelineGrid>,
    /// loop region.
    pub loop_region: Bind<Option<TimelineLoop>>,
    /// selected.
    pub selected: Bind<Option<String>>,
    /// current time.
    pub current_time: f32,
    /// playing.
    pub playing: bool,
    /// on play.
    pub on_play: Option<Callback<bool>>,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
    /// disabled.
    pub disabled: bool,
}

impl Default for MultitrackTimelineProps {
    fn default() -> Self {
        Self {
            tracks: Default::default(),
            clips: Default::default(),
            bpm: 120.0,
            length: Default::default(),
            zoom: Bind::default_value(24.0),
            zoom_range: (8.0, 160.0),
            snap: Bind::default_value(true),
            grid: Default::default(),
            loop_region: Default::default(),
            selected: Default::default(),
            current_time: Default::default(),
            playing: Default::default(),
            on_play: Default::default(),
            on_seek: Default::default(),
            disabled: Default::default(),
        }
    }
}

impl MultitrackTimelineProps {
    /// Sets tracks.
    #[must_use]
    pub fn tracks(mut self, value: Vec<TimelineTrack>) -> Self {
        self.tracks = value;
        self
    }

    /// Sets clips.
    #[must_use]
    pub fn clips(mut self, value: Bind<Vec<TimelineClip>>) -> Self {
        self.clips = value;
        self
    }

    /// Sets bpm.
    #[must_use]
    pub fn bpm(mut self, value: f32) -> Self {
        self.bpm = value;
        self
    }

    /// Sets length.
    #[must_use]
    pub fn length(mut self, value: Option<f32>) -> Self {
        self.length = value;
        self
    }

    /// Sets zoom.
    #[must_use]
    pub fn zoom(mut self, value: Bind<f32>) -> Self {
        self.zoom = value;
        self
    }

    /// Sets zoom range.
    #[must_use]
    pub fn zoom_range(mut self, value: (f32, f32)) -> Self {
        self.zoom_range = value;
        self
    }

    /// Sets snap.
    #[must_use]
    pub fn snap(mut self, value: Bind<bool>) -> Self {
        self.snap = value;
        self
    }

    /// Sets grid.
    #[must_use]
    pub fn grid(mut self, value: Bind<TimelineGrid>) -> Self {
        self.grid = value;
        self
    }

    /// Sets loop region.
    #[must_use]
    pub fn loop_region(mut self, value: Bind<Option<TimelineLoop>>) -> Self {
        self.loop_region = value;
        self
    }

    /// Sets selected.
    #[must_use]
    pub fn selected(mut self, value: Bind<Option<String>>) -> Self {
        self.selected = value;
        self
    }

    /// Sets current time.
    #[must_use]
    pub fn current_time(mut self, value: f32) -> Self {
        self.current_time = value;
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: bool) -> Self {
        self.playing = value;
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Arrange, trim and audition clips across tracks.
pub fn multitrack_timeline<M>(props: impl IntoValue<MultitrackTimelineProps, M>) -> Element {
    let props: Value<MultitrackTimelineProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let clips = once::use_model(data.with_untracked(|p| p.clips.clone()));
        let selected = once::use_model(data.with_untracked(|p| p.selected.clone()));
        let zoom = once::use_model(data.with_untracked(|p| p.zoom.clone()));
        let snap = once::use_model(data.with_untracked(|p| p.snap.clone()));
        let grid = once::use_model(data.with_untracked(|p| p.grid.clone()));
        let looping = once::use_model(data.with_untracked(|p| p.loop_region.clone()));
        let tracks = Computed::new(move || data.with(|p| p.tracks.clone()));
        let note = Signal::new(String::new());
        let scroll = gui::scroll::ScrollHandle::new();
        let ruler_start = Signal::new(None::<f32>);
        let off = move || data.with(|p| p.disabled);
        let pixels = move || {
            let (lo, hi) = data.with(|p| p.zoom_range);
            let v = zoom.get().unwrap_or(24.0);
            if lo.is_finite() && hi.is_finite() && v.is_finite() {
                v.clamp(lo.min(hi).max(1.0), lo.max(hi).max(1.0))
            } else {
                24.0
            }
        };
        let shift_zoom = move |factor: f32| {
            if gui::untrack(off) {
                return;
            }
            let (lo, hi) = data.with_untracked(|p| p.zoom_range);
            let next = gui::untrack(pixels) * factor;
            if lo.is_finite() && hi.is_finite() {
                zoom.set(next.clamp(lo.min(hi).max(1.0), lo.max(hi).max(1.0)));
            }
        };
        let extent = move || {
            data.with(|p| {
                p.length
                    .unwrap_or_else(|| {
                        clips
                            .with(|clips| {
                                clips
                                    .iter()
                                    .fold(0.0_f32, |end, clip| end.max(clip.start + clip.duration))
                            })
                            .unwrap_or(0.0)
                    })
                    .max(1.0)
            })
        };
        let update = move |id: &str, edit: &dyn Fn(&mut TimelineClip)| {
            if gui::untrack(off) {
                return;
            }
            let mut next = clips.get_untracked().unwrap_or_default();
            if let Some(clip) = next.iter_mut().find(|c| c.id == id) {
                edit(clip);
                note.set(format!("{} at {:.1} s", clip.name, clip.start));
                clips.set(next);
            }
        };
        panel(c, "multitrack-timeline")
            .padding(12.0)
            .gap(8.0)
            .overflow_x(Overflow::Scroll)
            .track_scroll(&scroll)
            .on_wheel(move |ev| {
                if (!ev.modifiers.control && !ev.modifiers.command) || gui::untrack(off) {
                    return false;
                }
                let (x, y) = scroll.offset();
                let pointer = (ev.x - ev.bounds.x).max(0.0);
                let at = (x + pointer) / gui::untrack(pixels);
                shift_zoom(if ev.dy < 0.0 { 1.15 } else { 1.0 / 1.15 });
                scroll.scroll_to(((at * gui::untrack(pixels) - pointer).max(0.0), y));
                true
            })
            .on_key_down(move |ev| {
                if let Some("+") = ev.text.as_deref() {
                    shift_zoom(1.25);
                    true
                } else if let Some("-") = ev.text.as_deref() {
                    shift_zoom(0.8);
                    true
                } else {
                    false
                }
            })
            .child(
                row(6.0)
                    .child(action(
                        "multitrack-timeline-play",
                        move || data.with(|p| if p.playing { "Pause" } else { "Play" }.into()),
                        move || off() || data.with(|p| p.on_play.is_none()),
                        move || {
                            source.now(|p| {
                                if !p.disabled
                                    && let Some(play) = &p.on_play
                                {
                                    play.call(!p.playing);
                                }
                            })
                        },
                    ))
                    .child(action(
                        "multitrack-timeline-snap",
                        move || {
                            if snap.get().unwrap_or(true) {
                                "Snap on"
                            } else {
                                "Snap off"
                            }
                            .into()
                        },
                        off,
                        move || snap.set(!snap.get_untracked().unwrap_or(true)),
                    ))
                    .child(action(
                        "multitrack-timeline-grid",
                        move || format!("Grid: {:?}", grid.get().unwrap_or_default()),
                        off,
                        move || {
                            grid.set(match grid.get_untracked().unwrap_or_default() {
                                TimelineGrid::Bar => TimelineGrid::Beat,
                                TimelineGrid::Beat => TimelineGrid::HalfBeat,
                                TimelineGrid::HalfBeat => TimelineGrid::Bar,
                            })
                        },
                    ))
                    .child(action(
                        "multitrack-timeline-zoom-out",
                        || "−".into(),
                        off,
                        move || shift_zoom(0.8),
                    ))
                    .child(action(
                        "multitrack-timeline-zoom-in",
                        || "+".into(),
                        off,
                        move || shift_zoom(1.25),
                    )),
            )
            .child(
                div()
                    .named("multitrack-timeline-ruler")
                    .height(30.0)
                    .background(move || c.get().inset)
                    .child(text_bound(move || {
                        format!(
                            "{:.1} / {:.1} s",
                            data.with(|p| time(p.current_time, extent())),
                            extent()
                        )
                    }))
                    .on_drag(move |ev| {
                        if gui::untrack(off) {
                            return;
                        }
                        let at = time((ev.x - ev.bounds.x) / gui::untrack(pixels), gui::untrack(extent));
                        match ev.phase {
                            DragPhase::Start => ruler_start.set(Some(at)),
                            DragPhase::Move => {
                                if ruler_start.get_untracked().is_some_and(|start| {
                                    (start - at).abs() * gui::untrack(pixels) > primitives::carousel::CLICK_SLOP
                                }) {
                                    gui::interact::claim_press();
                                }
                            }
                            DragPhase::Cancel => ruler_start.set(None),
                            DragPhase::End => {
                                if let Some(start) = ruler_start.get_untracked() {
                                    if (start - at).abs() * gui::untrack(pixels) > primitives::carousel::CLICK_SLOP {
                                        looping.set(Some(TimelineLoop {
                                            start: start.min(at),
                                            end: start.max(at),
                                        }));
                                    } else {
                                        source.now(|p| {
                                            if let Some(seek) = &p.on_seek {
                                                seek.call(at);
                                            }
                                        });
                                    }
                                }
                                ruler_start.set(None);
                            }
                        }
                    }),
            )
            .child(text_bound(move || {
                looping.get().flatten().map_or_else(
                    || "No loop".into(),
                    |r| format!("Loop {:.1} to {:.1} s", r.start, r.end),
                )
            }))
            .child(window(
                tracks,
                |t| t.id.clone(),
                400.0,
                move |track| {
                    row(6.0)
                        .child(text_bound(move || track.with(|t| t.name.clone())))
                        .child(
                            div()
                                .height(36.0)
                                .width(move || extent() * pixels())
                                .position(Position::Relative)
                                .child(keyed(
                                    move || {
                                        clips
                                            .with(|all| {
                                                track.with(|track| {
                                                    all.iter()
                                                        .filter(|clip| clip.track == track.id)
                                                        .cloned()
                                                        .collect::<Vec<_>>()
                                                })
                                            })
                                            .unwrap_or_default()
                                    },
                                    |clip| clip.id.clone(),
                                    move |id, clip| {
                                        let origin = Signal::new(None::<(f32, f32, bool, TimelineClip)>);
                                        let hit_id = id.clone();
                                        let key_id = id.clone();
                                        let drag_id = id.clone();
                                        action(
                                            "multitrack-timeline-clip",
                                            move || {
                                                clip.with(|c| {
                                                    format!(
                                                        "{} on {} · {:.1} s",
                                                        c.name,
                                                        track.with(|t| t.name.clone()),
                                                        c.start
                                                    )
                                                })
                                            },
                                            off,
                                            move || selected.set(Some(hit_id.clone())),
                                        )
                                        .position(Position::Absolute)
                                        .left(move || clip.with(|c| c.start.max(0.0)) * pixels())
                                        .width(move || clip.with(|c| c.duration.max(0.0)) * pixels())
                                        .aria_selected(move || Some(selected.get().flatten().as_ref() == Some(&id)))
                                        .on_drag(move |ev| {
                                            if gui::untrack(off) {
                                                return;
                                            }
                                            match ev.phase {
                                                DragPhase::Start => origin.set(Some((
                                                    ev.x,
                                                    ev.y,
                                                    ev.bounds.x + ev.bounds.width - ev.x <= 8.0,
                                                    clip.get_untracked(),
                                                ))),
                                                DragPhase::Move => {
                                                    if origin.with_untracked(|o| {
                                                        o.as_ref().is_some_and(|o| {
                                                            (o.0 - ev.x).abs().max((o.1 - ev.y).abs())
                                                                > primitives::carousel::CLICK_SLOP
                                                        })
                                                    }) {
                                                        gui::interact::claim_press();
                                                    }
                                                }
                                                DragPhase::Cancel => origin.set(None),
                                                DragPhase::End => {
                                                    if let Some((x, y, trim, from)) =
                                                        origin.get_untracked().filter(|o| {
                                                            (o.0 - ev.x).abs().max((o.1 - ev.y).abs())
                                                                > primitives::carousel::CLICK_SLOP
                                                        })
                                                    {
                                                        let step = grid
                                                            .get_untracked()
                                                            .unwrap_or_default()
                                                            .seconds(data.with_untracked(|p| p.bpm));
                                                        update(&drag_id, &|c| {
                                                            if c != &from {
                                                                return;
                                                            }
                                                            let delta = (ev.x - x) / gui::untrack(pixels);
                                                            let snap = snap.get_untracked().unwrap_or(true);
                                                            if trim {
                                                                c.duration = (snap_to(
                                                                    from.start + from.duration + delta,
                                                                    step,
                                                                    snap,
                                                                ) - from.start)
                                                                    .max(0.1);
                                                            } else {
                                                                c.start = snap_to(from.start + delta, step, snap);
                                                                let dy = ev.y - y;
                                                                tracks.with_untracked(|tracks| {
                                                                    let Some(index) =
                                                                        tracks.iter().position(|t| t.id == from.track)
                                                                    else {
                                                                        return;
                                                                    };
                                                                    let delta =
                                                                        crate::observability::parts::floor_count(
                                                                            f64::from((dy.abs() + 18.0) / 36.0),
                                                                        );
                                                                    let index = if dy < 0.0 {
                                                                        index.saturating_sub(delta)
                                                                    } else {
                                                                        index.saturating_add(delta)
                                                                    };
                                                                    if let Some(track) = tracks
                                                                        .get(index.min(tracks.len().saturating_sub(1)))
                                                                    {
                                                                        c.track.clone_from(&track.id);
                                                                    }
                                                                });
                                                            }
                                                        });
                                                    }
                                                    origin.set(None);
                                                }
                                            }
                                        })
                                        .on_key_down(move |ev| {
                                            if gui::untrack(off) {
                                                return false;
                                            }
                                            let left = ev.is(NamedKey::ArrowLeft);
                                            if left || ev.is(NamedKey::ArrowRight) {
                                                let grid = if ev.modifiers.shift {
                                                    TimelineGrid::Bar
                                                } else {
                                                    grid.get_untracked().unwrap_or_default()
                                                };
                                                let step = grid.seconds(data.with_untracked(|p| p.bpm))
                                                    * if left { -1.0 } else { 1.0 };
                                                update(&key_id, &|c| {
                                                    if ev.modifiers.alt {
                                                        c.duration = (c.duration + step).max(0.1);
                                                    } else {
                                                        c.start = (c.start + step).max(0.0);
                                                    }
                                                });
                                            } else if ev.is(NamedKey::ArrowUp) || ev.is(NamedKey::ArrowDown) {
                                                update(&key_id, &|c| {
                                                    tracks.with_untracked(|tracks| {
                                                        if let Some(i) = tracks.iter().position(|t| t.id == c.track) {
                                                            let to = if ev.is(NamedKey::ArrowUp) {
                                                                i.checked_sub(1)
                                                            } else {
                                                                i.checked_add(1)
                                                            };
                                                            if let Some(t) = to.and_then(|i| tracks.get(i)) {
                                                                c.track.clone_from(&t.id);
                                                            }
                                                        }
                                                    })
                                                });
                                            } else if ev.is(NamedKey::Delete) {
                                                let mut next = clips.get_untracked().unwrap_or_default();
                                                next.retain(|c| c.id != key_id);
                                                clips.set(next);
                                                if selected.get_untracked().flatten().as_ref() == Some(&key_id) {
                                                    selected.set(None);
                                                }
                                                note.set("Clip removed".into());
                                            } else {
                                                return false;
                                            }
                                            true
                                        })
                                    },
                                )),
                        )
                },
            ))
            .child(div().aria_live(Live::Polite).child(text_bound(move || note.get())))
    })
    .into_element()
}
