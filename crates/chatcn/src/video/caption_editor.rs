//! Non-overlapping caption cues, text editing, split and merge.
use super::parts::{
    ClipSource, Range, action, clamp, col, panel, picture, positive, quiet, range, row, status, title, toggle, windowed,
};
use crate::agents::parts::Latest;
use gui::TextField;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// A caption cue with stable identity and times in seconds.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CaptionCue {
    /// Stable identifier.
    pub id: String,
    /// The start for this record.
    pub start: f64,
    /// The end for this record.
    pub end: f64,
    /// The text for this record.
    pub text: String,
}

impl CaptionCue {
    setters!(id: String, start: f64, end: f64, text: String);
}
/// Inputs for [`caption_editor`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CaptionEditorProps {
    /// The cues for this configuration.
    pub cues: Vec<CaptionCue>,
    /// Callback invoked for cues change.
    pub on_cues_change: Option<gui::Callback<Vec<CaptionCue>>>,
    /// The duration for this configuration.
    pub duration: f64,
    /// The current time for this configuration.
    pub current_time: f64,
    /// Callback invoked for seek.
    pub on_seek: Option<gui::Callback<f64>>,
    /// The burn in for this configuration.
    pub burn_in: bool,
    /// Callback invoked for burn in change.
    pub on_burn_in_change: Option<gui::Callback<bool>>,
    /// The preview for this configuration.
    pub preview: Option<ClipSource>,
    /// The max reading speed for this configuration.
    pub max_reading_speed: f64,
}
impl Default for CaptionEditorProps {
    fn default() -> Self {
        Self {
            cues: Default::default(),
            on_cues_change: Default::default(),
            duration: Default::default(),
            current_time: Default::default(),
            on_seek: Default::default(),
            burn_in: Default::default(),
            on_burn_in_change: Default::default(),
            preview: Default::default(),
            max_reading_speed: 20.0,
        }
    }
}
impl CaptionEditorProps {
    setters!(cues: Vec<CaptionCue>, duration: f64, current_time: f64, burn_in: bool, preview: Option<ClipSource>, max_reading_speed: f64);
    /// Set the handler.
    #[must_use]
    pub fn on_cues_change(mut self, handler: impl Fn(Vec<CaptionCue>) + 'static) -> Self {
        self.on_cues_change = Some(gui::Callback::new(handler));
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
    pub fn on_burn_in_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_burn_in_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the caption editor.
pub fn caption_editor<M>(props: impl IntoValue<CaptionEditorProps, M>) -> Element {
    let props: Value<CaptionEditorProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let cues = Computed::new(move || data.with(|p| ordered(&p.cues)));
        let duration = move || positive(data.with(|p| p.duration));
        let at = move || clamp(data.with(|p| p.current_time), 0.0, duration());
        let disabled = move || data.with(|p| p.on_cues_change.is_none());
        let write = move |cues: Vec<CaptionCue>| {
            if let Some(f) = latest.now(|p| p.on_cues_change.clone()) {
                f.call(cues);
            }
        };
        panel("caption-editor")
            .child(title(|| "Captions".into()))
            .child(show(
                move || data.with(|p| p.preview.is_some()),
                move || {
                    picture(
                        move || data.with(|p| p.preview.as_ref().and_then(|s| s.frame_at(at()))),
                        || "Caption preview".into(),
                        || 140.0,
                    )
                },
            ))
            .child(status(move || {
                cues.with(|v| {
                    v.iter()
                        .find(|q| q.start <= at() && at() < q.end)
                        .map(|q| q.text.clone())
                        .unwrap_or_default()
                })
            }))
            .child(toggle(
                action(
                    "caption-editor-burn",
                    || "Burn into video".into(),
                    move || data.with(|p| p.on_burn_in_change.is_none()),
                    move || {
                        if let Some(f) = latest.now(|p| p.on_burn_in_change.clone()) {
                            f.call(!data.with_untracked(|p| p.burn_in));
                        }
                    },
                ),
                move || data.with(|p| p.burn_in),
            ))
            .child(show(
                move || cues.with(Vec::is_empty),
                move || status(|| "No captions yet".into()),
            ))
            .child(windowed(
                142.0,
                440.0,
                cues,
                |q| q.id.clone(),
                move |q| {
                    let id = move || q.with(|q| q.id.clone());
                    let field = TextField::new(String::new());
                    let view = move || q.with(|q| q.text.clone());
                    let source = super::parts::synced_field(view, move |text| {
                        let mut v = cues.get_untracked();
                        if let Some(q) = v.iter_mut().find(|q| q.id == gui::untrack(id)) {
                            q.text = text;
                            write(v);
                        }
                    })
                    .field(field)
                    .disabled(disabled)
                    .named("caption-editor-text")
                    .map(|i| i.aria_label("Caption text"));
                    let on_trim = move |head: bool, time: f64| {
                        let mut v = cues.get_untracked();
                        if trim_caption_cue(&mut v, &gui::untrack(id), head, time, gui::untrack(duration)) {
                            write(v);
                        }
                    };
                    let split = move || {
                        let mut rows = cues.get_untracked();
                        let id = gui::untrack(id);
                        let Some(index) = rows.iter().position(|q| q.id == id) else {
                            return;
                        };
                        let Some(before) = rows.get(index).cloned() else {
                            return;
                        };
                        let caret = field.edit.with_untracked(|s| s.caret);
                        if field.edit.with_untracked(|s| s.preedit().is_some()) || gui::untrack(view) != field.text() {
                            return;
                        }
                        let (Some(head), Some(tail)) = (before.text.get(..caret), before.text.get(caret..)) else {
                            return;
                        };
                        if head.trim().is_empty() || tail.trim().is_empty() || before.end - before.start < 0.8 {
                            return;
                        }
                        let count = crate::observability::parts::fd;
                        let split = clamp(
                            before.start
                                + (before.end - before.start) * count(head.chars().count())
                                    / count(before.text.chars().count()),
                            before.start + 0.4,
                            before.end - 0.4,
                        );
                        let next = unique_id(&id, &rows);
                        if let Some(q) = rows.get_mut(index) {
                            q.end = split;
                            q.text = head.to_owned();
                        }
                        rows.insert(
                            index.saturating_add(1),
                            CaptionCue::default()
                                .id(next)
                                .start(split)
                                .end(before.end)
                                .text(tail.to_owned()),
                        );
                        write(rows);
                    };
                    col(4.0)
                        .child(source)
                        .child(quiet(c, move || {
                            q.with(|q| {
                                let span = q.end - q.start;
                                if span <= 0.0 {
                                    return "Invalid cue timing".into();
                                }
                                let cps = crate::observability::parts::fd(q.text.chars().count()) / span;
                                if cps > data.with(|p| p.max_reading_speed) {
                                    format!("Too fast to read · {cps:.1} characters per second")
                                } else {
                                    format!("{:.1}–{:.1} s", q.start, q.end)
                                }
                            })
                        }))
                        .children([true, false].map(|head| {
                            range(
                                if head {
                                    "caption-editor-start"
                                } else {
                                    "caption-editor-end"
                                },
                                move || if head { "Cue start".into() } else { "Cue end".into() },
                                move || q.with(|q| if head { q.start } else { q.end }),
                                move || {
                                    let (min, max) =
                                        cues.with(|rows| limits(rows, &id(), head, duration()).unwrap_or((0.0, 0.0)));
                                    Range {
                                        min,
                                        max,
                                        step: 0.1,
                                        shift: 1.0,
                                        page: 2.0,
                                    }
                                },
                                move || q.with(|q| format!("{:.1} seconds", if head { q.start } else { q.end })),
                                disabled,
                                move |v| on_trim(head, v),
                            )
                        }))
                        .child(
                            row(5.0)
                                .child(action(
                                    "caption-editor-jump",
                                    || "Seek".into(),
                                    move || data.with(|p| p.on_seek.is_none()),
                                    move || {
                                        if let Some(f) = latest.now(|p| p.on_seek.clone()) {
                                            f.call(q.with_untracked(|q| q.start));
                                        }
                                    },
                                ))
                                .child(action(
                                    "caption-editor-split",
                                    || "Split at caret".into(),
                                    disabled,
                                    split,
                                ))
                                .child(action(
                                    "caption-editor-merge",
                                    || "Merge with next".into(),
                                    move || {
                                        disabled()
                                            || cues.with(|v| {
                                                !v.iter()
                                                    .position(|e| e.id == id())
                                                    .is_some_and(|i| i.saturating_add(1) < v.len())
                                            })
                                    },
                                    move || {
                                        let mut v = cues.get_untracked();
                                        let id = gui::untrack(id);
                                        let Some(i) = v.iter().position(|q| q.id == id) else {
                                            return;
                                        };
                                        let j = i.saturating_add(1);
                                        if j >= v.len() {
                                            return;
                                        }
                                        let right = v.remove(j);
                                        if let Some(left) = v.get_mut(i) {
                                            left.end = right.end;
                                            left.text = format!("{} {}", left.text, right.text);
                                        }
                                        write(v);
                                    },
                                )),
                        )
                },
            ))
    })
    .into_element()
}

fn ordered(cues: &[CaptionCue]) -> Vec<CaptionCue> {
    let mut result = cues.to_vec();
    result.sort_by(|a, b| a.start.total_cmp(&b.start));
    result
}
fn limits(rows: &[CaptionCue], id: &str, head: bool, duration: f64) -> Option<(f64, f64)> {
    let k = rows.iter().position(|q| q.id == id)?;
    let cue = rows.get(k)?;
    let before = k.checked_sub(1).and_then(|i| rows.get(i)).map_or(0.0, |q| q.end);
    let after = rows.get(k.saturating_add(1)).map_or(duration, |q| q.start);
    let range = if head {
        (before, (cue.end - 0.4).min(duration))
    } else {
        ((cue.start + 0.4).max(0.0), after.min(duration))
    };
    (range.0.is_finite() && range.1.is_finite() && range.0 <= range.1).then_some(range)
}
/// Apply a trim while preserving a 400 ms cue and adjacent boundaries.
pub fn trim_caption_cue(rows: &mut [CaptionCue], id: &str, head: bool, at: f64, duration: f64) -> bool {
    rows.sort_by(|a, b| a.start.total_cmp(&b.start));
    let Some((min, max)) = limits(rows, id, head, duration) else {
        return false;
    };
    let Some(q) = rows.iter_mut().find(|q| q.id == id) else {
        return false;
    };
    let next = clamp(at, min, max);
    let edge = if head { &mut q.start } else { &mut q.end };
    let changed = *edge != next;
    *edge = next;
    changed
}
fn unique_id(id: &str, rows: &[CaptionCue]) -> String {
    (1..=rows.len().saturating_add(1))
        .map(|i| format!("{id}-split-{i}"))
        .find(|id| !rows.iter().any(|r| &r.id == id))
        .unwrap_or_default()
}
