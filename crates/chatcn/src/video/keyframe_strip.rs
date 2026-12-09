//! Start, end and interior image slots with stable identity and bounded placement.
use super::parts::{
    OnePress, action, clamp, col, local, narrow, panel, picture, positive, quiet, row, status, title, windowed,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{NamedKey, Signal};
/// Placement in the clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyframeKind {
    /// The start case.
    #[default]
    Start,
    /// The interior case.
    Interior,
    /// The end case.
    End,
}
/// Image slot state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyframeStatus {
    /// The empty case.
    #[default]
    Empty,
    /// The loading case.
    Loading,
    /// The ready case.
    Ready,
    /// The error case.
    Error,
}
/// An independently replaceable frame slot.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Keyframe {
    /// Stable identifier.
    pub id: String,
    /// The kind for this record.
    pub kind: KeyframeKind,
    /// The time for this record.
    pub time: f64,
    /// The image for this record.
    pub image: Option<gui::ImageSource>,
    /// The status for this record.
    pub status: KeyframeStatus,
    /// Error message, if any.
    pub error: Option<String>,
}

impl Keyframe {
    setters!(id: String, kind: KeyframeKind, time: f64, image: Option<gui::ImageSource>, status: KeyframeStatus, error: Option<String>);
}
/// Labels for the slot controls.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KeyframeStripLabels {
    /// Display title.
    pub title: String,
    /// The start for this record.
    pub start: String,
    /// The end for this record.
    pub end: String,
    /// The middle for this record.
    pub middle: String,
    /// The choose for this record.
    pub choose: String,
    /// The replace for this record.
    pub replace: String,
    /// The remove for this record.
    pub remove: String,
}
impl Default for KeyframeStripLabels {
    fn default() -> Self {
        Self {
            title: "Keyframes".into(),
            start: "Start frame".into(),
            end: "End frame".into(),
            middle: "Keyframe".into(),
            choose: "Choose an image".into(),
            replace: "Replace".into(),
            remove: "Remove".into(),
        }
    }
}
impl KeyframeStripLabels {
    setters!(title: String, start: String, end: String, middle: String, choose: String, replace: String, remove: String);
}
/// Inputs for [`keyframe_strip`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KeyframeStripProps {
    /// The frames for this configuration.
    pub frames: Option<Vec<Keyframe>>,
    /// Initial frames when uncontrolled.
    pub default_frames: Vec<Keyframe>,
    /// Callback invoked for frames change.
    pub on_frames_change: Option<gui::Callback<Vec<Keyframe>>>,
    /// The duration for this configuration.
    pub duration: f64,
    /// The max frames for this configuration.
    pub max_frames: usize,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// Callback invoked for request image.
    pub on_request_image: Option<gui::Callback<String>>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<String>>,
    /// The labels for this configuration.
    pub labels: KeyframeStripLabels,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for KeyframeStripProps {
    fn default() -> Self {
        Self {
            frames: Default::default(),
            default_frames: Default::default(),
            on_frames_change: Default::default(),
            duration: 5.0,
            max_frames: 5,
            aspect_ratio: 16.0 / 9.0,
            on_request_image: Default::default(),
            on_retry: Default::default(),
            labels: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl KeyframeStripProps {
    setters!(frames: Option<Vec<Keyframe>>, default_frames: Vec<Keyframe>, duration: f64, max_frames: usize, aspect_ratio: f64, labels: KeyframeStripLabels, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_frames_change(mut self, handler: impl Fn(Vec<Keyframe>) + 'static) -> Self {
        self.on_frames_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_request_image(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_request_image = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the keyframe strip.
pub fn keyframe_strip<M>(props: impl IntoValue<KeyframeStripProps, M>) -> Element {
    let props: Value<KeyframeStripProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (frames, set) = local(data.with_untracked(|p| p.default_frames.clone()), move || {
            data.with(|p| p.frames.clone())
        });
        let rows = Computed::new(move || sorted(frames(), data.with(|p| p.duration)));
        let message = Signal::new(String::new());
        let disabled = move || data.with(|p| p.disabled);
        let apply = move |next: Vec<Keyframe>| set(next, latest.now(|p| p.on_frames_change.clone()));
        let remove = move |id: String| {
            if gui::untrack(disabled) {
                return;
            }
            let mut current = rows.get_untracked();
            if let Some(i) = current.iter().position(|f| f.id == id) {
                if current.get(i).is_some_and(|f| f.kind == KeyframeKind::Interior) {
                    current.remove(i);
                } else if let Some(f) = current.get_mut(i) {
                    f.image = None;
                    f.status = KeyframeStatus::Empty;
                    f.error = None;
                }
                apply(current);
                message.set("Frame removed".into());
            }
        };
        let request = move |id: String| {
            if !gui::untrack(disabled)
                && let Some(f) = latest.now(|p| p.on_request_image.clone())
            {
                f.call(id);
            }
        };
        panel("keyframe-strip")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .child(status(move || message.get()))
            .child(windowed(
                106.0,
                430.0,
                rows,
                |r| r.id.clone(),
                move |r| {
                    let id = move || r.with(|r| r.id.clone());
                    let retry = OnePress::new(move || r.with(|r| r.status));
                    let kind = move || r.with(|r| r.kind);
                    let label = move || {
                        data.with(|p| match kind() {
                            KeyframeKind::Start => p.labels.start.clone(),
                            KeyframeKind::Interior => p.labels.middle.clone(),
                            KeyframeKind::End => p.labels.end.clone(),
                        })
                    };
                    let next = move || rows.with(|rows| rows.iter().skip_while(|f| f.id != id()).nth(1).cloned());
                    let gap = move || next().map_or(0.0, |n| n.time - r.with(|r| r.time));
                    let can_insert = move || gap() > 0.02 && rows.with(Vec::len) < data.with(|p| p.max_frames);
                    col(5.0)
                        .child(
                            row(8.0)
                                .child(
                                    picture(
                                        move || r.with(|r| r.image.clone()),
                                        label,
                                        move || narrow(104.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)),
                                    )
                                    .width(104.0),
                                )
                                .child(
                                    col(4.0)
                                        .child(title(move || format!("{} · {:.2} s", label(), r.with(|r| r.time))))
                                        .child(
                                            action(
                                                "keyframe-strip-slot",
                                                move || {
                                                    data.with(|p| {
                                                        if r.with(|r| r.image.is_some()) {
                                                            p.labels.replace.clone()
                                                        } else {
                                                            p.labels.choose.clone()
                                                        }
                                                    })
                                                },
                                                move || disabled() || data.with(|p| p.on_request_image.is_none()),
                                                move || request(gui::untrack(id)),
                                            )
                                            .aria_label(move || {
                                                Some(format!(
                                                    "{}, {:.2} seconds: {}",
                                                    label(),
                                                    r.with(|r| r.time),
                                                    data.with(|p| p.labels.choose.clone())
                                                ))
                                            })
                                            .on_key_down(move |e| {
                                                if e.is(NamedKey::Delete)
                                                    && r.with_untracked(|r| r.status == KeyframeStatus::Empty)
                                                {
                                                    remove(gui::untrack(id));
                                                    true
                                                } else {
                                                    false
                                                }
                                            }),
                                        ),
                                ),
                        )
                        .child(show(
                            move || r.with(|r| r.status == KeyframeStatus::Loading),
                            move || status(|| "Loading frame".into()),
                        ))
                        .child(show(
                            move || r.with(|r| r.status == KeyframeStatus::Error),
                            move || {
                                row(5.0)
                                    .child(quiet(c, move || {
                                        r.with(|r| {
                                            r.error.clone().unwrap_or_else(|| "Image could not be loaded".into())
                                        })
                                    }))
                                    .child(action(
                                        "keyframe-strip-retry",
                                        || "Retry".into(),
                                        move || disabled() || data.with(|p| p.on_retry.is_none()),
                                        move || {
                                            if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                retry.run(|| {
                                                    f.call(gui::untrack(id));
                                                });
                                            }
                                        },
                                    ))
                            },
                        ))
                        .child(
                            row(5.0)
                                .child(show(
                                    move || r.with(|r| r.image.is_some() || r.kind == KeyframeKind::Interior),
                                    move || {
                                        action(
                                            "keyframe-strip-remove",
                                            move || data.with(|p| p.labels.remove.clone()),
                                            disabled,
                                            move || remove(gui::untrack(id)),
                                        )
                                    },
                                ))
                                .child(show(can_insert, move || {
                                    action(
                                        "keyframe-strip-insert",
                                        || "Add keyframe here".into(),
                                        disabled,
                                        move || {
                                            if !gui::untrack(can_insert) {
                                                return;
                                            }
                                            let mut rows = rows.get_untracked();
                                            let mid = r.with_untracked(|r| r.time) + gui::untrack(gap) * 0.5;
                                            let id = unique(&rows);
                                            rows.push(
                                                Keyframe::default().id(id).kind(KeyframeKind::Interior).time(mid),
                                            );
                                            apply(sorted(rows, data.with_untracked(|p| p.duration)));
                                            message.set(format!("Keyframe added at {mid:.2} seconds"));
                                        },
                                    )
                                    .aria_label(move || Some(format!("Add a keyframe here, {:.2} seconds gap", gap())))
                                })),
                        )
                },
            ))
    })
    .into_element()
}

fn sorted(mut rows: Vec<Keyframe>, duration: f64) -> Vec<Keyframe> {
    let duration = positive(duration);
    for row in &mut rows {
        row.time = match row.kind {
            KeyframeKind::Start => 0.0,
            KeyframeKind::End => duration,
            KeyframeKind::Interior => clamp(row.time, 0.0, duration),
        };
    }
    if !rows.iter().any(|f| f.kind == KeyframeKind::Start) {
        rows.push(Keyframe::default().id(unique(&rows)));
    }
    if !rows.iter().any(|f| f.kind == KeyframeKind::End) {
        rows.push(
            Keyframe::default()
                .id(unique(&rows))
                .kind(KeyframeKind::End)
                .time(duration),
        );
    }
    rows.sort_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then_with(|| a.time.total_cmp(&b.time)));
    rows
}
fn rank(kind: KeyframeKind) -> u8 {
    match kind {
        KeyframeKind::Start => 0,
        KeyframeKind::Interior => 1,
        KeyframeKind::End => 2,
    }
}
fn unique(rows: &[Keyframe]) -> String {
    (0..=rows.len())
        .map(|n| format!("frame-{n}"))
        .find(|id| !rows.iter().any(|r| &r.id == id))
        .unwrap_or_default()
}
