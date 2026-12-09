//! Review a voice and face pairing against the original at the same time.
use super::parts::{
    ClipSource, OnePress, Range, VideoSpan, action, clamp, clock_text, col, narrow, panel, picture, positive, quiet,
    range, row, status, title, unit, windowed,
};
use crate::agents::parts::Latest;
use gui::Role;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// Sync processing state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LipsyncStatus {
    /// The idle case.
    #[default]
    Idle,
    /// The analyzing case.
    Analyzing,
    /// The rendering case.
    Rendering,
    /// The ready case.
    Ready,
    /// The error case.
    Error,
}
/// Treatment of a voice track longer than the clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LipsyncFit {
    /// The loop case.
    #[default]
    Loop,
    /// The hold case.
    Hold,
    /// The trim case.
    Trim,
}
/// Take shown on the review stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LipsyncView {
    /// The original case.
    #[default]
    Original,
    /// The synced case.
    Synced,
}
/// The original face footage.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LipsyncFace {
    /// Display label.
    pub label: String,
    /// The duration for this record.
    pub duration: f64,
    /// The preview for this record.
    pub preview: Option<ClipSource>,
    /// The face box for this record.
    pub face_box: Option<(f64, f64, f64, f64)>,
}

impl LipsyncFace {
    setters!(label: String, duration: f64, preview: Option<ClipSource>, face_box: Option<(f64,f64,f64,f64)>);
}
/// The voice lane.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LipsyncVoice {
    /// Display label.
    pub label: String,
    /// The duration for this record.
    pub duration: f64,
    /// The peaks for this record.
    pub peaks: Vec<f32>,
}

impl LipsyncVoice {
    setters!(label: String, duration: f64, peaks: Vec<f32>);
}
/// A timed sync warning.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LipsyncIssue {
    /// Stable identifier.
    pub id: String,
    /// The span for this record.
    pub span: VideoSpan,
    /// Display label.
    pub label: String,
}

impl LipsyncIssue {
    setters!(id: String, span: VideoSpan, label: String);
}
/// Result footage and confidence samples.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LipsyncResult {
    /// The score for this record.
    pub score: f64,
    /// The confidence for this record.
    pub confidence: Vec<f64>,
    /// The issues for this record.
    pub issues: Vec<LipsyncIssue>,
    /// The preview for this record.
    pub preview: Option<ClipSource>,
}

impl LipsyncResult {
    setters!(score: f64, confidence: Vec<f64>, issues: Vec<LipsyncIssue>, preview: Option<ClipSource>);
}
/// Inputs for [`lipsync_panel`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LipsyncPanelProps {
    /// The face for this configuration.
    pub face: Option<LipsyncFace>,
    /// The voice for this configuration.
    pub voice: Option<LipsyncVoice>,
    /// The status for this configuration.
    pub status: LipsyncStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Error message, if any.
    pub error: Option<String>,
    /// The result for this configuration.
    pub result: Option<LipsyncResult>,
    /// The fit for this configuration.
    pub fit: LipsyncFit,
    /// Callback invoked for fit change.
    pub on_fit_change: Option<gui::Callback<LipsyncFit>>,
    /// The offset for this configuration.
    pub offset: f64,
    /// Callback invoked for offset change.
    pub on_offset_change: Option<gui::Callback<f64>>,
    /// The view for this configuration.
    pub view: LipsyncView,
    /// Callback invoked for view change.
    pub on_view_change: Option<gui::Callback<LipsyncView>>,
    /// The current time for this configuration.
    pub current_time: f64,
    /// Callback invoked for seek.
    pub on_seek: Option<gui::Callback<f64>>,
    /// The threshold for this configuration.
    pub threshold: f64,
    /// Callback invoked for sync.
    pub on_sync: Option<gui::Callback<()>>,
    /// Callback invoked for cancel.
    pub on_cancel: Option<gui::Callback<()>>,
    /// Callback invoked for pick face.
    pub on_pick_face: Option<gui::Callback<()>>,
    /// Callback invoked for pick voice.
    pub on_pick_voice: Option<gui::Callback<()>>,
}
impl Default for LipsyncPanelProps {
    fn default() -> Self {
        Self {
            face: Default::default(),
            voice: Default::default(),
            status: Default::default(),
            progress: Default::default(),
            error: Default::default(),
            result: Default::default(),
            fit: Default::default(),
            on_fit_change: Default::default(),
            offset: Default::default(),
            on_offset_change: Default::default(),
            view: Default::default(),
            on_view_change: Default::default(),
            current_time: Default::default(),
            on_seek: Default::default(),
            threshold: 0.65,
            on_sync: Default::default(),
            on_cancel: Default::default(),
            on_pick_face: Default::default(),
            on_pick_voice: Default::default(),
        }
    }
}
impl LipsyncPanelProps {
    setters!(face: Option<LipsyncFace>, voice: Option<LipsyncVoice>, status: LipsyncStatus, progress: Option<f64>, error: Option<String>, result: Option<LipsyncResult>, fit: LipsyncFit, offset: f64, view: LipsyncView, current_time: f64, threshold: f64);
    /// Set the handler.
    #[must_use]
    pub fn on_fit_change(mut self, handler: impl Fn(LipsyncFit) + 'static) -> Self {
        self.on_fit_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_offset_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_offset_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_view_change(mut self, handler: impl Fn(LipsyncView) + 'static) -> Self {
        self.on_view_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_seek = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_sync(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_sync = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_cancel(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_pick_face(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_pick_face = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_pick_voice(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_pick_voice = Some(gui::Callback::new(move |()| handler()));
        self
    }
}
/// Build the lipsync panel.
pub fn lipsync_panel<M>(props: impl IntoValue<LipsyncPanelProps, M>) -> Element {
    let props: Value<LipsyncPanelProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let stage = move || data.with(|p| p.face.as_ref().map_or(0.0, |f| positive(f.duration)));
        let voice = move || data.with(|p| p.voice.as_ref().map_or(0.0, |v| positive(v.duration)));
        let duration = move || {
            data.with(|p| {
                if p.fit == LipsyncFit::Trim {
                    stage()
                } else {
                    stage().max(voice())
                }
            })
        };
        let at = move || clamp(data.with(|p| p.current_time), 0.0, duration());
        let busy = move || data.with(|p| matches!(p.status, LipsyncStatus::Analyzing | LipsyncStatus::Rendering));
        let guard = OnePress::new(move || data.with(|p| p.status));
        let seek = move |t| {
            if let Some(f) = latest.now(|p| p.on_seek.clone()) {
                f.call(clamp(t, 0.0, gui::untrack(duration)));
            }
        };
        let issues =
            Computed::new(move || data.with(|p| p.result.as_ref().map_or_else(Vec::new, |r| r.issues.clone())));
        panel("lipsync-panel")
            .child(title(|| "Lip sync".into()))
            .child(
                gui::div()
                    .position(Position::Relative)
                    .child(picture(
                        move || {
                            data.with(|p| {
                                let source = if p.view == LipsyncView::Synced {
                                    p.result.as_ref().and_then(|r| r.preview.as_ref())
                                } else {
                                    p.face.as_ref().and_then(|f| f.preview.as_ref())
                                }?;
                                let seconds = at();
                                let t = if p.fit == LipsyncFit::Loop
                                    && source.duration() > 0.0
                                    && seconds > source.duration()
                                {
                                    seconds.rem_euclid(source.duration())
                                } else {
                                    seconds
                                };
                                source.frame_at(t)
                            })
                        },
                        move || data.with(|p| format!("{:?} take", p.view)),
                        || 140.0,
                    ))
                    .child(show(
                        move || {
                            data.with(|p| {
                                p.status == LipsyncStatus::Analyzing
                                    && p.face.as_ref().is_some_and(|f| f.face_box.is_some())
                            })
                        },
                        move || {
                            let read =
                                move || data.with(|p| p.face.as_ref().and_then(|f| f.face_box).unwrap_or_default());
                            gui::div()
                                .position(Position::Absolute)
                                .left(move || pct(narrow(unit(read().0) * 100.0)))
                                .top(move || pct(narrow(unit(read().1) * 100.0)))
                                .width(move || pct(narrow(unit(read().2) * 100.0)))
                                .height(move || pct(narrow(unit(read().3) * 100.0)))
                                .border(1.0)
                                .border_color(move || c.get().accent)
                                .aria_hidden(true)
                        },
                    )),
            )
            .child(
                row(5.0)
                    .child(action(
                        "lipsync-panel-face",
                        move || {
                            data.with(|p| {
                                p.face
                                    .as_ref()
                                    .map_or_else(|| "Choose face clip".into(), |v| v.label.clone())
                            })
                        },
                        move || busy() || data.with(|p| p.on_pick_face.is_none()),
                        move || {
                            if let Some(f) = latest.now(|p| p.on_pick_face.clone()) {
                                f.call(());
                            }
                        },
                    ))
                    .child(action(
                        "lipsync-panel-voice",
                        move || {
                            data.with(|p| {
                                p.voice
                                    .as_ref()
                                    .map_or_else(|| "Choose voice track".into(), |v| v.label.clone())
                            })
                        },
                        move || busy() || data.with(|p| p.on_pick_voice.is_none()),
                        move || {
                            if let Some(f) = latest.now(|p| p.on_pick_voice.clone()) {
                                f.call(());
                            }
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.result.is_some()),
                move || {
                    crate::observability::parts::segmented(
                        c,
                        "lipsync-panel-view",
                        "Take",
                        vec![("Original", LipsyncView::Original), ("Synced", LipsyncView::Synced)],
                        move || data.with(|p| p.view),
                        move |view| {
                            if let Some(f) = latest.now(|p| p.on_view_change.clone()) {
                                f.call(view);
                            }
                        },
                    )
                },
            ))
            .child(show(
                move || voice() > stage() && stage() > 0.0,
                move || {
                    crate::observability::parts::segmented(
                        c,
                        "lipsync-panel-fit",
                        "Voice exceeds clip",
                        vec![
                            ("Loop clip", LipsyncFit::Loop),
                            ("Hold last frame", LipsyncFit::Hold),
                            ("Trim voice", LipsyncFit::Trim),
                        ],
                        move || data.with(|p| p.fit),
                        move |fit| {
                            if let Some(f) = latest.now(|p| p.on_fit_change.clone()) {
                                f.call(fit);
                            }
                        },
                    )
                },
            ))
            .child(show(
                move || data.with(|p| p.voice.is_some()),
                move || {
                    gui::div()
                        .position(Position::Relative)
                        .height(36.0)
                        .background(move || c.get().inset)
                        .child(super::parts::envelope(
                            move || data.with(|p| p.voice.as_ref().map_or_else(Vec::new, |v| v.peaks.clone())),
                            move || super::parts::ratio(at() - data.with(|p| p.offset) / 1000.0, voice()),
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.result.as_ref().is_some_and(|r| !r.confidence.is_empty())),
                move || {
                    use crate::observability::parts::{Mark, Sketch, sketch};
                    gui::div()
                        .position(Position::Relative)
                        .height(24.0)
                        .role(Role::Image)
                        .aria_label("Confidence over time")
                        .child(sketch(move || {
                            let t = c.get();
                            let marks = data.with(|p| {
                                let Some(result) = p.result.as_ref() else {
                                    return Vec::new();
                                };
                                let n = result.confidence.len();
                                let denom = crate::observability::parts::fd(n.max(1));
                                result
                                    .confidence
                                    .iter()
                                    .enumerate()
                                    .map(|(i, &confidence)| {
                                        let x = narrow(crate::observability::parts::fd(i) / denom);
                                        Mark::Line {
                                            pts: vec![(x, 1.0), (x, narrow(1.0 - unit(confidence)))],
                                            color: if confidence < p.threshold {
                                                t.status.amber.fg
                                            } else {
                                                t.accent
                                            },
                                            width: 1.0,
                                            dash: None,
                                        }
                                    })
                                    .collect()
                            });
                            Sketch { relative: true, marks }
                        }))
                },
            ))
            .child(range(
                "lipsync-panel-playhead",
                || "Voice lane".into(),
                at,
                move || Range {
                    min: 0.0,
                    max: duration(),
                    step: 0.5,
                    shift: 2.0,
                    page: 5.0,
                },
                move || clock_text(at()),
                move || data.with(|p| p.on_seek.is_none()),
                seek,
            ))
            .child(range(
                "lipsync-panel-offset",
                || "Voice offset".into(),
                move || data.with(|p| clamp(p.offset, -200.0, 200.0)),
                || Range {
                    min: -200.0,
                    max: 200.0,
                    step: 5.0,
                    shift: 25.0,
                    page: 50.0,
                },
                move || format!("{:.0} milliseconds", data.with(|p| p.offset)),
                move || busy() || data.with(|p| p.on_offset_change.is_none()),
                move |v| {
                    if let Some(f) = latest.now(|p| p.on_offset_change.clone()) {
                        f.call(v.round());
                    }
                },
            ))
            .child(status(move || {
                data.with(|p| match p.status {
                    LipsyncStatus::Idle => "Ready to sync".into(),
                    LipsyncStatus::Analyzing => "Finding the face".into(),
                    LipsyncStatus::Rendering => p.progress.map_or_else(
                        || "Syncing frames".into(),
                        |v| format!("Syncing frames · {:.0}%", unit(v) * 100.0),
                    ),
                    LipsyncStatus::Ready => p.result.as_ref().map_or_else(
                        || "Sync complete".into(),
                        |r| {
                            if r.score < p.threshold {
                                format!("Poor sync · {:.0}% confidence", unit(r.score) * 100.0)
                            } else {
                                format!("{:.0}% confidence", unit(r.score) * 100.0)
                            }
                        },
                    ),
                    LipsyncStatus::Error => String::new(),
                })
            }))
            .child(show(
                move || data.with(|p| p.status == LipsyncStatus::Error),
                move || {
                    col(0.0).role(Role::Alert).child(quiet(c, move || {
                        data.with(|p| {
                            p.error
                                .clone()
                                .unwrap_or_else(|| "Sync failed. Choose a clear face clip and try again.".into())
                        })
                    }))
                },
            ))
            .child(windowed(
                34.0,
                180.0,
                issues,
                |r| r.id.clone(),
                move |issue| {
                    action(
                        "lipsync-panel-issue",
                        move || issue.with(|i| format!("{} · {}", clock_text(i.span.start), i.label)),
                        move || data.with(|p| p.on_seek.is_none()),
                        move || seek(issue.with_untracked(|i| i.span.start)),
                    )
                },
            ))
            .child(action(
                "lipsync-panel-sync",
                move || if busy() { "Cancel".into() } else { "Sync".into() },
                move || {
                    data.with(|p| {
                        if busy() {
                            p.on_cancel.is_none()
                        } else {
                            p.face.is_none() || p.voice.is_none() || p.on_sync.is_none()
                        }
                    })
                },
                move || {
                    if gui::untrack(busy) {
                        if let Some(f) = latest.now(|p| p.on_cancel.clone())
                            && guard.take()
                        {
                            f.call(());
                        }
                    } else if let Some(f) = latest.now(|p| p.on_sync.clone()) {
                        guard.run(|| {
                            f.call(());
                        });
                    }
                },
            ))
    })
    .into_element()
}
