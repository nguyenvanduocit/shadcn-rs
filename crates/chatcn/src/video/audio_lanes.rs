//! Mix level, mute, solo and voice ducking on a shared time axis.
use super::parts::{
    Range, VideoSpan, action, clamp, clock_text, col, narrow, panel, positive, quiet, range, ratio, row, status, title,
    toggle, windowed,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// Role of a lane in the mix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioLaneKind {
    /// The music case.
    #[default]
    Music,
    /// The sound case.
    Sound,
    /// The voice case.
    Voice,
}
/// An audio clip and its visible envelope.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AudioLaneClip {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// The span for this record.
    pub span: VideoSpan,
    /// The peaks for this record.
    pub peaks: Vec<f32>,
}

impl AudioLaneClip {
    setters!(id: String, label: String, span: VideoSpan, peaks: Vec<f32>);
}
/// A mix lane with its own gain and mute state.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AudioLane {
    /// Stable identifier.
    pub id: String,
    /// The kind for this record.
    pub kind: AudioLaneKind,
    /// The name for this record.
    pub name: String,
    /// The clips for this record.
    pub clips: Vec<AudioLaneClip>,
    /// The gain for this record.
    pub gain: f64,
    /// The muted for this record.
    pub muted: bool,
    /// The solo for this record.
    pub solo: bool,
    /// The duck under voice for this record.
    pub duck_under_voice: bool,
}

impl AudioLane {
    setters!(id: String, kind: AudioLaneKind, name: String, clips: Vec<AudioLaneClip>, gain: f64, muted: bool, solo: bool, duck_under_voice: bool);
}
/// Inputs for [`audio_lanes`].
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AudioLanesProps {
    /// The lanes for this configuration.
    pub lanes: Vec<AudioLane>,
    /// Callback invoked for lanes change.
    pub on_lanes_change: Option<gui::Callback<Vec<AudioLane>>>,
    /// The duration for this configuration.
    pub duration: f64,
    /// The current time for this configuration.
    pub current_time: f64,
    /// Callback invoked for seek.
    pub on_seek: Option<gui::Callback<f64>>,
}

impl AudioLanesProps {
    setters!(lanes: Vec<AudioLane>, duration: f64, current_time: f64);
    /// Set the handler.
    #[must_use]
    pub fn on_lanes_change(mut self, handler: impl Fn(Vec<AudioLane>) + 'static) -> Self {
        self.on_lanes_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_seek = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the audio lanes.
pub fn audio_lanes<M>(props: impl IntoValue<AudioLanesProps, M>) -> Element {
    let props: Value<AudioLanesProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let lanes = Computed::new(move || data.with(|p| p.lanes.clone()));
        let has_solo = Computed::new(move || lanes.with(|v| v.iter().any(|l| l.solo)));
        let voice = Computed::new(move || {
            lanes.with(|v| {
                v.iter()
                    .filter(|l| l.kind == AudioLaneKind::Voice && !l.muted && (!has_solo.get() || l.solo))
                    .flat_map(|l| l.clips.iter().cloned())
                    .collect::<Vec<_>>()
            })
        });
        let duration = move || positive(data.with(|p| p.duration));
        let current = move || clamp(data.with(|p| p.current_time), 0.0, duration());
        let seek = move |time: f64| {
            if let Some(f) = latest.now(|p| p.on_seek.clone()) {
                f.call(clamp(time, 0.0, gui::untrack(duration)));
            }
        };
        panel("audio-lanes")
            .child(title(|| "Audio mix".into()))
            .child(range(
                "audio-lanes-seek",
                || "Audio playhead".into(),
                current,
                move || Range::time(duration(), 0.1),
                move || clock_text(current()),
                move || data.with(|p| p.on_seek.is_none()),
                seek,
            ))
            .child(show(
                move || lanes.with(Vec::is_empty),
                move || status(|| "No audio lanes".into()),
            ))
            .child(windowed(
                108.0,
                440.0,
                lanes,
                |l| l.id.clone(),
                move |lane| {
                    let edit = move |op: MixEdit| {
                        let mut next = lanes.get_untracked();
                        let id = lane.with_untracked(|l| l.id.clone());
                        let Some(l) = next.iter_mut().find(|l| l.id == id) else {
                            return;
                        };
                        match op {
                            MixEdit::Mute => l.muted = !l.muted,
                            MixEdit::Solo => l.solo = !l.solo,
                            MixEdit::Gain(v) => l.gain = clamp(v, -30.0, 6.0),
                        }
                        if let Some(f) = latest.now(|p| p.on_lanes_change.clone()) {
                            f.call(next);
                        }
                    };
                    let blocked = move || data.with(|p| p.on_lanes_change.is_none());
                    let gain = move || lane.with(|l| clamp(l.gain, -30.0, 6.0));
                    let silent = move || lane.with(|l| l.muted || (has_solo.get() && !l.solo));
                    col(5.0)
                        .child(
                            row(6.0)
                                .child(title(move || lane.with(|l| l.name.clone())))
                                .child(toggle(
                                    action(
                                        "audio-lanes-mute",
                                        || "Mute".into(),
                                        blocked,
                                        move || edit(MixEdit::Mute),
                                    )
                                    .aria_label(move || Some(lane.with(|l| format!("Mute {}", l.name)))),
                                    move || lane.with(|l| l.muted),
                                ))
                                .child(toggle(
                                    action(
                                        "audio-lanes-solo",
                                        || "Solo".into(),
                                        blocked,
                                        move || edit(MixEdit::Solo),
                                    )
                                    .aria_label(move || Some(lane.with(|l| format!("Solo {}", l.name)))),
                                    move || lane.with(|l| l.solo),
                                )),
                        )
                        .child(show(silent, move || {
                            quiet(c, move || {
                                lane.with(|l| {
                                    if l.muted {
                                        "Muted".into()
                                    } else {
                                        "Silent while another lane is soloed".into()
                                    }
                                })
                            })
                        }))
                        .child(range(
                            "audio-lanes-gain",
                            move || lane.with(|l| format!("{} gain", l.name)),
                            gain,
                            || Range {
                                min: -30.0,
                                max: 6.0,
                                step: 1.0,
                                shift: 3.0,
                                page: 6.0,
                            },
                            move || format!("{:.0} dB", gain()),
                            blocked,
                            move |v| edit(MixEdit::Gain(v)),
                        ))
                        .child(
                            gui::div()
                                .position(Position::Relative)
                                .height(28.0)
                                .width(pct(100.0))
                                .overflow(Overflow::Hidden)
                                .background(move || c.get().inset)
                                .child(super::parts::keyed(
                                    move || lane.with(|l| l.clips.clone()),
                                    |clip| clip.id.clone(),
                                    move |r| {
                                        let span = move || r.item().span.bounded(duration());
                                        action(
                                            "audio-lanes-clip",
                                            move || r.item().label,
                                            move || data.with(|p| p.on_seek.is_none()),
                                            move || seek(gui::untrack(span).start),
                                        )
                                        .position(Position::Absolute)
                                        .left(move || pct(narrow(ratio(span().start, duration()) * 100.0)))
                                        .width(move || pct(narrow(ratio(span().length(), duration()) * 100.0)))
                                        .child(super::parts::envelope(
                                            move || r.item().peaks,
                                            move || ratio(current() - span().start, span().length()),
                                        ))
                                        .aria_label(move || {
                                            Some(format!(
                                                "{}, {} to {}",
                                                r.item().label,
                                                clock_text(span().start),
                                                clock_text(span().end)
                                            ))
                                        })
                                    },
                                ))
                                .child(show(
                                    move || lane.with(|l| l.kind == AudioLaneKind::Music && l.duck_under_voice),
                                    move || {
                                        gui::div()
                                            .position(Position::Absolute)
                                            .bottom(0.0)
                                            .width(pct(100.0))
                                            .height(4.0)
                                            .child(super::parts::keyed(
                                                move || voice.get(),
                                                |r| r.id.clone(),
                                                move |r| {
                                                    gui::div()
                                                        .position(Position::Absolute)
                                                        .left(move || {
                                                            pct(narrow(ratio(r.item().span.start, duration()) * 100.0))
                                                        })
                                                        .width(move || {
                                                            pct(narrow(
                                                                ratio(r.item().span.length(), duration()) * 100.0,
                                                            ))
                                                        })
                                                        .height(4.0)
                                                        .background(move || c.get().status.amber.fg)
                                                        .aria_label("Ducked under voice")
                                                },
                                            ))
                                    },
                                )),
                        )
                },
            ))
    })
    .into_element()
}
enum MixEdit {
    Mute,
    Solo,
    Gain(f64),
}
