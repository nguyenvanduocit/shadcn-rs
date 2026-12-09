//! An editable storyboard with shot-scoped generation and reorder.
use super::camera_motion_picker::{CameraMotionPickerProps, CameraMove, camera_motion_picker, describe_camera_moves};
use super::duration_picker::{DurationPickerProps, VideoModelLimits, duration_picker};
use super::parts::{
    OnePress, action, alt_target, clamp, col, local, move_index, narrow, panel, picture, quiet, row, status,
    synced_field, title, unit, windowed,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, Signal};
/// Generation state per shot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StoryboardStatus {
    /// The draft case.
    #[default]
    Draft,
    /// The generating case.
    Generating,
    /// The ready case.
    Ready,
    /// The failed case.
    Failed,
}
/// Editable shot values and host-supplied render state.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StoryboardShot {
    /// Stable identifier.
    pub id: String,
    /// The prompt for this record.
    pub prompt: String,
    /// The seconds for this record.
    pub seconds: f64,
    /// The camera for this record.
    pub camera: Vec<CameraMove>,
    /// The image for this record.
    pub image: Option<gui::ImageSource>,
    /// The status for this record.
    pub status: StoryboardStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Error message, if any.
    pub error: Option<String>,
}
impl Default for StoryboardShot {
    fn default() -> Self {
        Self {
            id: Default::default(),
            prompt: Default::default(),
            seconds: 5.0,
            camera: Default::default(),
            image: Default::default(),
            status: Default::default(),
            progress: Default::default(),
            error: Default::default(),
        }
    }
}
impl StoryboardShot {
    setters!(id: String, prompt: String, seconds: f64, camera: Vec<CameraMove>, image: Option<gui::ImageSource>, status: StoryboardStatus, progress: Option<f64>, error: Option<String>);
}
/// Storyboard labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShotStoryboardLabels {
    /// Display title.
    pub title: String,
    /// The add for this record.
    pub add: String,
    /// The empty for this record.
    pub empty: String,
}
impl Default for ShotStoryboardLabels {
    fn default() -> Self {
        Self {
            title: "Storyboard".into(),
            add: "Add shot".into(),
            empty: "No shots yet".into(),
        }
    }
}
impl ShotStoryboardLabels {
    setters!(title: String, add: String, empty: String);
}
/// Inputs for [`shot_storyboard`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShotStoryboardProps {
    /// The shots for this configuration.
    pub shots: Option<Vec<StoryboardShot>>,
    /// Initial shots when uncontrolled.
    pub default_shots: Vec<StoryboardShot>,
    /// Callback invoked for shots change.
    pub on_shots_change: Option<gui::Callback<Vec<StoryboardShot>>>,
    /// The limits for this configuration.
    pub limits: VideoModelLimits,
    /// The balance for this configuration.
    pub balance: Option<f64>,
    /// Callback invoked for generate all.
    pub on_generate_all: Option<gui::Callback<Vec<StoryboardShot>>>,
    /// Callback invoked for generate.
    pub on_generate: Option<gui::Callback<String>>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<String>>,
    /// Callback invoked for stop.
    pub on_stop: Option<gui::Callback<String>>,
    /// The create shot for this configuration.
    pub create_shot: Option<gui::Callback<(), StoryboardShot>>,
    /// The max shots for this configuration.
    pub max_shots: usize,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The labels for this configuration.
    pub labels: ShotStoryboardLabels,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for ShotStoryboardProps {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            default_shots: Default::default(),
            on_shots_change: Default::default(),
            limits: Default::default(),
            balance: Default::default(),
            on_generate_all: Default::default(),
            on_generate: Default::default(),
            on_retry: Default::default(),
            on_stop: Default::default(),
            create_shot: Default::default(),
            max_shots: 12,
            aspect_ratio: 16.0 / 9.0,
            labels: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl ShotStoryboardProps {
    setters!(shots: Option<Vec<StoryboardShot>>, default_shots: Vec<StoryboardShot>, limits: VideoModelLimits, balance: Option<f64>, create_shot: Option<gui::Callback<(),StoryboardShot>>, max_shots: usize, aspect_ratio: f64, labels: ShotStoryboardLabels, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_shots_change(mut self, handler: impl Fn(Vec<StoryboardShot>) + 'static) -> Self {
        self.on_shots_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_generate_all(mut self, handler: impl Fn(Vec<StoryboardShot>) + 'static) -> Self {
        self.on_generate_all = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_generate = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_stop = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the shot storyboard.
pub fn shot_storyboard<M>(props: impl IntoValue<ShotStoryboardProps, M>) -> Element {
    let props: Value<ShotStoryboardProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (shots, set_shots) = local(data.with_untracked(|p| p.default_shots.clone()), move || {
            data.with(|p| p.shots.clone())
        });
        let rows = Computed::new(shots);
        let disabled = move || data.with(|p| p.disabled);
        let report = Signal::new(String::new());
        let save = move |v| set_shots(v, latest.now(|p| p.on_shots_change.clone()));
        let modify = move |id: String, action: ShotEdit| {
            if gui::untrack(disabled) {
                return;
            }
            let mut v = rows.get_untracked();
            let Some(i) = v.iter().position(|r| r.id == id) else {
                return;
            };
            let Some(r) = v.get_mut(i) else {
                return;
            };
            if r.status == StoryboardStatus::Generating {
                return;
            }
            match action {
                ShotEdit::Move(to) => {
                    if move_index(&mut v, i, to) {
                        report.set(format!("Moved shot to {}", to.saturating_add(1)));
                    } else {
                        return;
                    }
                }
                ShotEdit::Delete => {
                    v.remove(i);
                    report.set("Shot removed".into());
                }
                ShotEdit::Prompt(p) => r.prompt = p,
                ShotEdit::Length(s) => r.seconds = latest.now(|p| p.limits.snap(s)),
                ShotEdit::Camera(m) => r.camera = m,
            }
            save(v);
        };
        let eligible = move || {
            data.with(|p| {
                rows.with(|v| {
                    v.iter()
                        .filter(|r| {
                            r.status == StoryboardStatus::Draft
                                && !r.prompt.trim().is_empty()
                                && p.limits.allows(r.seconds)
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        };
        let total = move || data.with(|p| eligible().iter().map(|r| p.limits.cost(r.seconds)).sum::<f64>());
        let affordable = move |cost| data.with(|p| p.balance.is_none_or(|v| v.is_finite() && cost <= v));
        let all_guard = OnePress::new(move || rows.get());
        panel("shot-storyboard")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .child(status(move || report.get()))
            .child(show(
                move || rows.with(Vec::is_empty),
                move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(
                row(5.0)
                    .child(action(
                        "shot-storyboard-add",
                        move || data.with(|p| p.labels.add.clone()),
                        move || disabled() || rows.with(Vec::len) >= data.with(|p| p.max_shots),
                        move || {
                            let mut v = rows.get_untracked();
                            let mut next = latest
                                .now(|p| p.create_shot.as_ref().and_then(|f| f.call(())))
                                .unwrap_or_default();
                            if next.id.is_empty() || v.iter().any(|r| r.id == next.id) {
                                let Some(id) = (1..=v.len().saturating_add(1))
                                    .map(|i| format!("shot-{i}"))
                                    .find(|id| !v.iter().any(|r| &r.id == id))
                                else {
                                    return;
                                };
                                next.id = id;
                            }
                            next.seconds = latest.now(|p| p.limits.snap(next.seconds));
                            v.push(next);
                            save(v);
                            report.set("Shot added".into());
                        },
                    ))
                    .child(action(
                        "shot-storyboard-generate-all",
                        move || format!("Generate all · {} credits", total()),
                        move || {
                            disabled()
                                || eligible().is_empty()
                                || !affordable(total())
                                || data.with(|p| p.on_generate_all.is_none())
                        },
                        move || {
                            let v = gui::untrack(eligible);
                            if !v.is_empty()
                                && gui::untrack(|| affordable(total()))
                                && let Some(f) = latest.now(|p| p.on_generate_all.clone())
                            {
                                all_guard.run(|| {
                                    f.call(v);
                                });
                            }
                        },
                    )),
            )
            .child(show(
                move || !affordable(total()),
                move || status(|| "Not enough credits for all shots".into()),
            ))
            .child(windowed(
                220.0,
                500.0,
                rows,
                |r| r.id.clone(),
                move |shot| {
                    let id = move || shot.with(|r| r.id.clone());
                    let position = move || rows.with(|v| v.iter().position(|r| r.id == id()).unwrap_or_default());
                    let busy = move || shot.with(|r| r.status) == StoryboardStatus::Generating;
                    let blocked = move || disabled() || busy();
                    let editing = Signal::new(false);
                    let anchor = Signal::new(None::<f32>);
                    let guard = OnePress::new(move || shot.with(|r| r.status));
                    let edit = move |change| modify(gui::untrack(id), change);
                    col(6.0)
                        .named("shot-storyboard-card")
                        .focusable()
                        .aria_label(move || {
                            Some(shot.with(|r| {
                                format!(
                                    "Shot {}, {} seconds, {}",
                                    position().saturating_add(1),
                                    r.seconds,
                                    describe_camera_moves(&r.camera)
                                )
                            }))
                        })
                        .on_key_down(move |e| {
                            if gui::untrack(blocked) {
                                return false;
                            }
                            if let Some(to) = alt_target(e, gui::untrack(position), rows.with_untracked(Vec::len)) {
                                edit(ShotEdit::Move(to));
                                true
                            } else {
                                false
                            }
                        })
                        .on_drag(move |e| {
                            if e.phase == DragPhase::Cancel {
                                anchor.set(None);
                                return;
                            }
                            if gui::untrack(blocked) {
                                return;
                            }
                            if e.phase == DragPhase::Start {
                                anchor.set((!e.on_control).then_some(e.y));
                                return;
                            }
                            let Some(y) = anchor.get_untracked() else {
                                return;
                            };
                            let dy = e.y - y;
                            if e.phase == DragPhase::Move && dy.abs() > primitives::carousel::CLICK_SLOP {
                                gui::interact::claim_press();
                            }
                            if e.phase == DragPhase::End {
                                anchor.set(None);
                                let i = gui::untrack(position);
                                let n = usize::try_from(crate::observability::parts::round_count(f64::from(
                                    dy.abs() / e.bounds.height.max(1.0),
                                )))
                                .unwrap_or(usize::MAX);
                                edit(ShotEdit::Move(if dy < 0.0 {
                                    i.saturating_sub(n)
                                } else {
                                    i.saturating_add(n).min(rows.with_untracked(Vec::len).saturating_sub(1))
                                }));
                            }
                        })
                        .child(title(move || format!("Shot {}", position().saturating_add(1))))
                        .child(
                            row(8.0)
                                .child(
                                    picture(
                                        move || shot.with(|s| s.image.clone()),
                                        move || format!("Still for shot {}", position().saturating_add(1)),
                                        move || narrow(124.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)),
                                    )
                                    .width(124.0),
                                )
                                .child(
                                    col(5.0)
                                        .child(
                                            synced_field(
                                                move || shot.with(|r| r.prompt.clone()),
                                                move |p| edit(ShotEdit::Prompt(p)),
                                            )
                                            .named("shot-storyboard-prompt")
                                            .placeholder("Describe the shot")
                                            .disabled(blocked),
                                        )
                                        .child(quiet(c, move || {
                                            shot.with(|s| {
                                                format!("{} s · {}", s.seconds, describe_camera_moves(&s.camera))
                                            })
                                        }))
                                        .child(action(
                                            "shot-storyboard-edit",
                                            || "Length and camera".into(),
                                            blocked,
                                            move || editing.set(!editing.get_untracked()),
                                        )),
                                ),
                        )
                        .child(show(
                            move || editing.get() && !busy(),
                            move || {
                                col(5.0)
                                    .child(duration_picker(move || {
                                        DurationPickerProps::default()
                                            .value(Some(shot.with(|r| r.seconds)))
                                            .limits(data.with(|p| p.limits.clone()))
                                            .disabled(blocked())
                                            .on_value_change(move |v| edit(ShotEdit::Length(v)))
                                    }))
                                    .child(camera_motion_picker(move || {
                                        CameraMotionPickerProps::default()
                                            .value(Some(shot.with(|r| r.camera.clone())))
                                            .disabled(blocked())
                                            .on_value_change(move |v| edit(ShotEdit::Camera(v)))
                                    }))
                            },
                        ))
                        .child(status(move || {
                            shot.with(|r| match r.status {
                                StoryboardStatus::Draft => "Draft".into(),
                                StoryboardStatus::Ready => "Ready".into(),
                                StoryboardStatus::Generating => r.progress.map_or_else(
                                    || "Generating".into(),
                                    |v| format!("Generating · {:.0}%", unit(v) * 100.0),
                                ),
                                StoryboardStatus::Failed => r.error.clone().unwrap_or_else(|| "Shot failed".into()),
                            })
                        }))
                        .child(
                            row(5.0)
                                .child(action(
                                    "shot-storyboard-generate",
                                    move || {
                                        shot.with(|r| {
                                            match r.status {
                                                StoryboardStatus::Generating => "Stop",
                                                StoryboardStatus::Failed => "Retry",
                                                StoryboardStatus::Draft | StoryboardStatus::Ready => "Generate",
                                            }
                                            .into()
                                        })
                                    },
                                    move || {
                                        disabled()
                                            || shot.with(|r| {
                                                data.with(|p| match r.status {
                                                    StoryboardStatus::Generating => p.on_stop.is_none(),
                                                    _ => {
                                                        r.prompt.trim().is_empty()
                                                            || !p.limits.allows(r.seconds)
                                                            || !affordable(p.limits.cost(r.seconds))
                                                            || if r.status == StoryboardStatus::Failed {
                                                                p.on_retry.is_none()
                                                            } else {
                                                                p.on_generate.is_none()
                                                            }
                                                    }
                                                })
                                            })
                                    },
                                    move || {
                                        let state = shot.with_untracked(|r| r.status);
                                        if let Some(f) = latest.now(|p| match state {
                                            StoryboardStatus::Generating => p.on_stop.clone(),
                                            StoryboardStatus::Failed => p.on_retry.clone(),
                                            _ => p.on_generate.clone(),
                                        }) {
                                            if state == StoryboardStatus::Generating {
                                                if guard.take() {
                                                    f.call(gui::untrack(id));
                                                }
                                            } else {
                                                guard.run(|| {
                                                    f.call(gui::untrack(id));
                                                });
                                            }
                                        }
                                    },
                                ))
                                .child(action(
                                    "shot-storyboard-remove",
                                    || "Remove shot".into(),
                                    blocked,
                                    move || edit(ShotEdit::Delete),
                                )),
                        )
                },
            ))
    })
    .into_element()
}
enum ShotEdit {
    Move(usize),
    Delete,
    Prompt(String),
    Length(f64),
    Camera(Vec<CameraMove>),
}
