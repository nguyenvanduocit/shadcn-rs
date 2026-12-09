//! Assemble takes into an ordered sequence and preview transitions at a common clock.
use super::parts::{
    ClipSource, OnePress, Range, action, alt_target, animate, clamp, clock_text, col, local, move_index, narrow, panel,
    picture, positive, quiet, range, row, status, title, unit, windowed,
};
use super::timecode::{FrameRate, frame_to_seconds};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
/// Transition to the next take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SequenceTransition {
    /// The cut case.
    #[default]
    Cut,
    /// The dissolve case.
    Dissolve,
}
/// Host export state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SequenceExportStatus {
    /// The idle case.
    #[default]
    Idle,
    /// The encoding case.
    Encoding,
    /// The done case.
    Done,
    /// The failed case.
    Failed,
}
/// A take, its selected length and outgoing transition.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SequenceShot {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// The source for this record.
    pub source: Option<ClipSource>,
    /// The duration for this record.
    pub duration: f64,
    /// The transition for this record.
    pub transition: SequenceTransition,
    /// The transition seconds for this record.
    pub transition_seconds: f64,
}
impl Default for SequenceShot {
    fn default() -> Self {
        Self {
            id: Default::default(),
            label: Default::default(),
            source: Default::default(),
            duration: Default::default(),
            transition: Default::default(),
            transition_seconds: 0.5,
        }
    }
}
impl SequenceShot {
    setters!(id: String, label: String, source: Option<ClipSource>, duration: f64, transition: SequenceTransition, transition_seconds: f64);
}
/// Sequencer labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShotSequencerLabels {
    /// Display title.
    pub title: String,
    /// The empty for this record.
    pub empty: String,
    /// The export for this record.
    pub export: String,
}
impl Default for ShotSequencerLabels {
    fn default() -> Self {
        Self {
            title: "Shot sequence".into(),
            empty: "No shots in the sequence".into(),
            export: "Export sequence".into(),
        }
    }
}
impl ShotSequencerLabels {
    setters!(title: String, empty: String, export: String);
}
/// The host's typed export request.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SequenceExport {
    /// The shots for this record.
    pub shots: Vec<SequenceShot>,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// The size for this record.
    pub size: (u32, u32),
    /// The file name for this record.
    pub file_name: String,
}

impl SequenceExport {
    setters!(shots: Vec<SequenceShot>, fps: FrameRate, size: (u32,u32), file_name: String);
}
/// Inputs for [`shot_sequencer`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShotSequencerProps {
    /// The shots for this configuration.
    pub shots: Option<Vec<SequenceShot>>,
    /// Initial shots when uncontrolled.
    pub default_shots: Vec<SequenceShot>,
    /// Callback invoked for shots change.
    pub on_shots_change: Option<gui::Callback<Vec<SequenceShot>>>,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The export size for this configuration.
    pub export_size: (u32, u32),
    /// Callback invoked for export.
    pub on_export: Option<gui::Callback<SequenceExport>>,
    /// Callback invoked for exported.
    pub on_exported: Option<gui::Callback<String>>,
    /// The export status for this configuration.
    pub export_status: SequenceExportStatus,
    /// The export progress for this configuration.
    pub export_progress: Option<f64>,
    /// The exported for this configuration.
    pub exported: Option<String>,
    /// Error message, if any.
    pub error: Option<String>,
    /// The file name for this configuration.
    pub file_name: String,
    /// The labels for this configuration.
    pub labels: ShotSequencerLabels,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for ShotSequencerProps {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            default_shots: Default::default(),
            on_shots_change: Default::default(),
            fps: Default::default(),
            aspect_ratio: 16.0 / 9.0,
            export_size: (1920, 1080),
            on_export: Default::default(),
            on_exported: Default::default(),
            export_status: Default::default(),
            export_progress: Default::default(),
            exported: Default::default(),
            error: Default::default(),
            file_name: "sequence.mp4".into(),
            labels: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl ShotSequencerProps {
    setters!(shots: Option<Vec<SequenceShot>>, default_shots: Vec<SequenceShot>, fps: FrameRate, aspect_ratio: f64, export_size: (u32,u32), export_status: SequenceExportStatus, export_progress: Option<f64>, exported: Option<String>, error: Option<String>, file_name: String, labels: ShotSequencerLabels, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_shots_change(mut self, handler: impl Fn(Vec<SequenceShot>) + 'static) -> Self {
        self.on_shots_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(SequenceExport) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_exported(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_exported = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the shot sequencer.
pub fn shot_sequencer<M>(props: impl IntoValue<ShotSequencerProps, M>) -> Element {
    let props: Value<ShotSequencerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (shots, set) = local(data.with_untracked(|p| p.default_shots.clone()), move || {
            data.with(|p| p.shots.clone())
        });
        let rows = Computed::new(shots);
        let begins = Computed::new(move || rows.with(|r| positions(r)));
        let time = Signal::new(0.0);
        let playing = Signal::new(false);
        let rate = Signal::new(1.0_f64);
        let message = Signal::new(String::new());
        let duration = move || {
            rows.with(|r| {
                begins.with(|b| b.last().copied().unwrap_or_default() + r.last().map_or(0.0, |r| positive(r.duration)))
            })
        };
        let current = move || clamp(time.get(), 0.0, duration());
        let play = move || {
            if playing.get_untracked() {
                playing.set(false);
            } else if gui::untrack(duration) > 0.0 {
                if gui::untrack(current) >= gui::untrack(duration) {
                    time.set(0.0);
                }
                playing.set(true);
            }
        };
        let disabled = move || data.with(|p| p.disabled);
        let seek = move |v| time.set(clamp(v, 0.0, gui::untrack(duration)));
        animate(
            move || playing.get() && !disabled(),
            move |dt| {
                let next = gui::untrack(current) + rate.get_untracked() * dt;
                let end = gui::untrack(duration);
                if next <= 0.0 || next >= end {
                    playing.set(false);
                }
                seek(next);
            },
        );
        let sample =
            Computed::new(move || begins.with(|starts| rows.with(|rows| sample_sequence(rows, starts, current()))));
        let guard = OnePress::new(move || data.with(|p| p.export_status));
        let export_file = move || data.with(|p| (p.export_status, p.exported.clone()));
        let _export = gui::watch(export_file, move |(state, path), _| {
            if *state == SequenceExportStatus::Done
                && let Some(path) = path
            {
                if let Some(f) = latest.now(|p| p.on_exported.clone()) {
                    f.call(path.clone());
                }
            }
        });
        let height = move || narrow(320.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0));
        panel("shot-sequencer")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .on_key_down(move |e| {
                if gui::untrack(disabled) {
                    return false;
                }
                if e.is(gui::NamedKey::Space) || matches!(e.text.as_deref(), Some("k" | "K")) {
                    if !e.repeat {
                        play();
                    }
                    return true;
                }
                match e.text.as_deref() {
                    Some("j" | "J" | "l" | "L") => {
                        let sign = if matches!(e.text.as_deref(), Some("j" | "J")) {
                            -1.0
                        } else {
                            1.0
                        };
                        let old = rate.get_untracked();
                        rate.set(if playing.get_untracked() && old.signum() == sign {
                            sign * (old.abs() * 2.0).min(8.0)
                        } else {
                            sign
                        });
                        playing.set(true);
                    }
                    Some("," | ".") => {
                        let step = frame_to_seconds(1, data.with_untracked(|p| p.fps));
                        playing.set(false);
                        seek(gui::untrack(current) + if e.text.as_deref() == Some(",") { -step } else { step });
                    }
                    _ => return false,
                }
                true
            })
            .child(show(
                move || rows.with(Vec::is_empty),
                move || status(move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(show(
                move || !rows.with(Vec::is_empty),
                move || {
                    gui::div()
                        .position(Position::Relative)
                        .child(picture(
                            move || sample.with(|s| s.base.clone()),
                            || "Sequence preview".into(),
                            height,
                        ))
                        .child(show(
                            move || sample.with(|s| s.overlay.is_some()),
                            move || {
                                picture(move || sample.with(|s| s.overlay.clone()), || "Dissolve".into(), height)
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(0.0)
                                    .opacity(move || narrow(sample.with(|s| s.alpha)))
                                    .aria_hidden(true)
                            },
                        ))
                },
            ))
            .child(range(
                "shot-sequencer-time",
                || "Sequence time".into(),
                current,
                move || Range::time(duration(), frame_to_seconds(1, data.with(|p| p.fps))),
                move || clock_text(current()),
                disabled,
                seek,
            ))
            .child(
                row(6.0)
                    .child(action(
                        "shot-sequencer-play",
                        move || if playing.get() { "Pause".into() } else { "Play".into() },
                        move || disabled() || duration() == 0.0,
                        play,
                    ))
                    .child(quiet(c, move || format!("{} total", clock_text(duration())))),
            )
            .child(status(move || message.get()))
            .child(windowed(
                70.0,
                340.0,
                rows,
                |r| r.id.clone(),
                move |r| {
                    let index = move || {
                        rows.with(|v| {
                            v.iter()
                                .position(|s| s.id == r.with(|r| r.id.clone()))
                                .unwrap_or_default()
                        })
                    };
                    let jump = move || {
                        seek(begins.with_untracked(|b| b.get(gui::untrack(index)).copied().unwrap_or_default()))
                    };
                    col(4.0)
                        .on_key_down(move |e| {
                            if gui::untrack(disabled) {
                                return false;
                            }
                            let from = gui::untrack(index);
                            if let Some(to) = alt_target(e, from, rows.with_untracked(Vec::len)) {
                                let mut v = rows.get_untracked();
                                if move_index(&mut v, from, to) {
                                    set(v, latest.now(|p| p.on_shots_change.clone()));
                                    message.set(format!("Shot moved to {}", to.saturating_add(1)));
                                }
                                return true;
                            }
                            false
                        })
                        .child(action(
                            "shot-sequencer-shot",
                            move || r.with(|r| format!("{} · {} s", r.label, r.duration)),
                            disabled,
                            jump,
                        ))
                        .child(
                            crate::observability::parts::segmented(
                                c,
                                "shot-sequencer-transition",
                                "Outgoing transition",
                                vec![
                                    ("Cut", SequenceTransition::Cut),
                                    ("Crossfade", SequenceTransition::Dissolve),
                                ],
                                move || r.with(|r| r.transition),
                                move |t| {
                                    if gui::untrack(disabled) {
                                        return;
                                    }
                                    let mut v = rows.get_untracked();
                                    if let Some(r) = v.get_mut(gui::untrack(index)) {
                                        r.transition = t;
                                        set(v, latest.now(|p| p.on_shots_change.clone()));
                                    }
                                },
                            )
                            .disabled(disabled),
                        )
                },
            ))
            .child(action(
                "shot-sequencer-export",
                move || data.with(|p| p.labels.export.clone()),
                move || {
                    disabled()
                        || rows.with(Vec::is_empty)
                        || data.with(|p| p.on_export.is_none() || p.export_status == SequenceExportStatus::Encoding)
                },
                move || {
                    if let Some(f) = latest.now(|p| p.on_export.clone()) {
                        let req = latest.now(|p| {
                            SequenceExport::default()
                                .shots(rows.get_untracked())
                                .fps(p.fps)
                                .size(p.export_size)
                                .file_name(p.file_name.clone())
                        });
                        guard.run(|| {
                            f.call(req);
                        });
                    }
                },
            ))
            .child(show(
                move || data.with(|p| p.export_status == SequenceExportStatus::Encoding),
                move || {
                    shadcn::progress(move || {
                        data.with(|p| p.export_progress.map_or(f32::NAN, |v| narrow(unit(v) * 100.0)))
                    })
                    .aria_label("Export progress")
                },
            ))
            .child(show(
                move || data.with(|p| p.export_status == SequenceExportStatus::Failed),
                move || {
                    col(0.0).role(Role::Alert).child(quiet(c, move || {
                        data.with(|p| p.error.clone().unwrap_or_else(|| "Export failed".into()))
                    }))
                },
            ))
            .child(show(
                move || data.with(|p| p.export_status == SequenceExportStatus::Done),
                move || status(|| "Export ready".into()),
            ))
    })
    .into_element()
}

fn overlap(a: &SequenceShot, b: &SequenceShot) -> f64 {
    if a.transition == SequenceTransition::Dissolve {
        positive(a.transition_seconds)
            .min(positive(a.duration) * 0.5)
            .min(positive(b.duration) * 0.5)
    } else {
        0.0
    }
}
fn positions(rows: &[SequenceShot]) -> Vec<f64> {
    let mut position = 0.0;
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let start = position;
            let mix = rows.get(i.saturating_add(1)).map_or(0.0, |n| overlap(r, n));
            position += positive(r.duration) - mix;
            start
        })
        .collect()
}
/// Length of the timeline after accounting for overlapping transitions.
#[must_use]
pub fn sequence_duration(rows: &[SequenceShot]) -> f64 {
    positions(rows).last().copied().unwrap_or_default() + rows.last().map_or(0.0, |r| positive(r.duration))
}
#[derive(Clone, Default, PartialEq)]
struct Sample {
    base: Option<gui::ImageSource>,
    overlay: Option<gui::ImageSource>,
    alpha: f64,
}
fn sample_sequence(rows: &[SequenceShot], starts: &[f64], at: f64) -> Sample {
    let i = starts.partition_point(|&start| start <= at).saturating_sub(1);
    let (Some(row), Some(start)) = (rows.get(i), starts.get(i)) else {
        return Sample::default();
    };
    let frame = |r: &SequenceShot, t| r.source.as_ref().and_then(|s| s.frame_at(t));
    let current = frame(row, at - start);
    if let Some(prev) = i.checked_sub(1)
        && let (Some(other), Some(other_start)) = (rows.get(prev), starts.get(prev))
    {
        let span = overlap(other, row);
        if span > 0.0 && at < start + span {
            return Sample {
                base: frame(other, at - other_start),
                overlay: current,
                alpha: unit((at - start) / span),
            };
        }
    }
    Sample {
        base: current,
        ..Sample::default()
    }
}
