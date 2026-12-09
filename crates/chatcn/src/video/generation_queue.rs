//! Windowed generation jobs with accessible reorder, progress and decisions.
use super::parts::{
    OnePress, action, alt_target, clamp, col, local, move_index, narrow, panel, picture, positive, quiet, row, status,
    title, toggle, unit, windowed,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, Role, Signal};
/// Progress state of a generation job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum QueueJobStatus {
    /// The waiting case.
    #[default]
    Waiting,
    /// The rendering case.
    Rendering,
    /// The done case.
    Done,
    /// The failed case.
    Failed,
    /// The canceled case.
    Canceled,
}
/// A job identified across every status update.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct QueueJob {
    /// Stable identifier.
    pub id: String,
    /// The prompt for this record.
    pub prompt: String,
    /// The status for this record.
    pub status: QueueJobStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// The eta for this record.
    pub eta: Option<std::time::Duration>,
    /// The thumbnail for this record.
    pub thumbnail: Option<gui::ImageSource>,
    /// The meta for this record.
    pub meta: String,
    /// The credits for this record.
    pub credits: f64,
    /// Error message, if any.
    pub error: Option<String>,
}

impl QueueJob {
    setters!(id: String, prompt: String, status: QueueJobStatus, progress: Option<f64>, eta: Option<std::time::Duration>, thumbnail: Option<gui::ImageSource>, meta: String, credits: f64, error: Option<String>);
}
/// Queue labels and status words.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GenerationQueueLabels {
    /// Display title.
    pub title: String,
    /// The empty for this record.
    pub empty: String,
    /// The notify for this record.
    pub notify: String,
    /// The clear for this record.
    pub clear: String,
    /// The waiting for this record.
    pub waiting: String,
    /// The rendering for this record.
    pub rendering: String,
    /// The done for this record.
    pub done: String,
    /// The failed for this record.
    pub failed: String,
    /// The canceled for this record.
    pub canceled: String,
}
impl Default for GenerationQueueLabels {
    fn default() -> Self {
        Self {
            title: "Generation queue".into(),
            empty: "No jobs in the queue".into(),
            notify: "Notify me".into(),
            clear: "Clear finished".into(),
            waiting: "Waiting".into(),
            rendering: "Rendering".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            canceled: "Canceled".into(),
        }
    }
}
impl GenerationQueueLabels {
    setters!(title: String, empty: String, notify: String, clear: String, waiting: String, rendering: String, done: String, failed: String, canceled: String);
}
/// Inputs for [`generation_queue`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GenerationQueueProps {
    /// The jobs for this configuration.
    pub jobs: Vec<QueueJob>,
    /// Callback invoked for jobs change.
    pub on_jobs_change: Option<gui::Callback<Vec<QueueJob>>>,
    /// Callback invoked for cancel.
    pub on_cancel: Option<gui::Callback<String>>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<String>>,
    /// Callback invoked for remove.
    pub on_remove: Option<gui::Callback<String>>,
    /// Callback invoked for open.
    pub on_open: Option<gui::Callback<String>>,
    /// Callback invoked for clear finished.
    pub on_clear_finished: Option<gui::Callback<()>>,
    /// The notify for this configuration.
    pub notify: Option<bool>,
    /// Initial notify when uncontrolled.
    pub default_notify: bool,
    /// Callback invoked for notify change.
    pub on_notify_change: Option<gui::Callback<bool>>,
    /// The spent for this configuration.
    pub spent: Option<f64>,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The labels for this configuration.
    pub labels: GenerationQueueLabels,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for GenerationQueueProps {
    fn default() -> Self {
        Self {
            jobs: Default::default(),
            on_jobs_change: Default::default(),
            on_cancel: Default::default(),
            on_retry: Default::default(),
            on_remove: Default::default(),
            on_open: Default::default(),
            on_clear_finished: Default::default(),
            notify: Default::default(),
            default_notify: Default::default(),
            on_notify_change: Default::default(),
            spent: Default::default(),
            aspect_ratio: 16.0 / 9.0,
            labels: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl GenerationQueueProps {
    setters!(jobs: Vec<QueueJob>, notify: Option<bool>, default_notify: bool, spent: Option<f64>, aspect_ratio: f64, labels: GenerationQueueLabels, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_jobs_change(mut self, handler: impl Fn(Vec<QueueJob>) + 'static) -> Self {
        self.on_jobs_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_cancel(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_cancel = Some(gui::Callback::new(handler));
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
    pub fn on_remove(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_clear_finished(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_clear_finished = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_notify_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_notify_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the generation queue.
pub fn generation_queue<M>(props: impl IntoValue<GenerationQueueProps, M>) -> Element {
    let props: Value<GenerationQueueProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (notify, set_notify) = local(data.with_untracked(|p| p.default_notify), move || {
            data.with(|p| p.notify)
        });
        let ordered = Computed::new(move || {
            data.with(|p| {
                let mut jobs = p.jobs.clone();
                jobs.sort_by_key(|j| j.status.bucket());
                jobs
            })
        });
        let waiting = Computed::new(move || {
            ordered.with(|p| {
                p.iter()
                    .filter(|j| j.status == QueueJobStatus::Waiting)
                    .map(|j| j.id.clone())
                    .collect::<Vec<_>>()
            })
        });
        let change = Signal::new(String::new());
        let blocked = move || data.with(|p| p.disabled);
        let reorder = move |id: String, target: usize| {
            if gui::untrack(blocked) {
                return false;
            }
            let mut jobs = ordered.get_untracked();
            let mut pending = jobs
                .iter()
                .filter(|j| j.status == QueueJobStatus::Waiting)
                .cloned()
                .collect::<Vec<_>>();
            let Some(from) = pending.iter().position(|j| j.id == id) else {
                return false;
            };
            if !move_index(&mut pending, from, target) {
                return false;
            }
            let Some(callback) = latest.now(|p| p.on_jobs_change.clone()) else {
                return false;
            };
            let word = pending.get(target).map(|j| j.prompt.clone()).unwrap_or_default();
            let mut rows = pending.into_iter();
            for job in &mut jobs {
                if job.status == QueueJobStatus::Waiting
                    && let Some(next) = rows.next()
                {
                    *job = next;
                }
            }
            callback.call(jobs);
            change.set(format!("Moved {word} to place {}", target.saturating_add(1)));
            true
        };
        panel("generation-queue")
            .child(
                row(6.0)
                    .child(title(move || data.with(|p| p.labels.title.clone())))
                    .child(toggle(
                        action(
                            "generation-queue-notify",
                            move || data.with(|p| p.labels.notify.clone()),
                            blocked,
                            move || {
                                set_notify(!gui::untrack(notify), latest.now(|p| p.on_notify_change.clone()));
                            },
                        ),
                        notify,
                    ))
                    .child(show(
                        move || {
                            data.with(|p| p.on_clear_finished.is_some())
                                && ordered.with(|j| j.iter().any(|j| j.status.finished()))
                        },
                        move || {
                            let guard = OnePress::new(move || ordered.get());
                            action(
                                "generation-queue-clear",
                                move || data.with(|p| p.labels.clear.clone()),
                                blocked,
                                move || {
                                    if let Some(f) = latest.now(|p| p.on_clear_finished.clone())
                                        && guard.take()
                                    {
                                        f.call(());
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(status(move || {
                let credits = data.with(|p| {
                    p.spent.unwrap_or_else(|| {
                        p.jobs
                            .iter()
                            .filter(|j| matches!(j.status, QueueJobStatus::Done | QueueJobStatus::Rendering))
                            .map(|j| positive(j.credits))
                            .sum()
                    })
                });
                format!("{credits} credits spent")
            }))
            .child(status(move || change.get()))
            .child(show(
                move || ordered.with(Vec::is_empty),
                move || status(move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(windowed(
                108.0,
                460.0,
                ordered,
                |j| j.id.clone(),
                move |job| {
                    let id = move || job.with(|j| j.id.clone());
                    let index = move || waiting.with(|rows| rows.iter().position(|x| *x == id()));
                    let position = move || {
                        index()
                            .map(|i| format!("{} in line", i.saturating_add(1)))
                            .unwrap_or_default()
                    };
                    let guard = OnePress::new(move || job.with(|j| (j.id.clone(), j.status)));
                    let anchor = Signal::new(None::<f32>);
                    let movable = move || !blocked() && index().is_some() && data.with(|p| p.on_jobs_change.is_some());
                    col(5.0)
                        .named("generation-queue-job")
                        .role(Role::Group)
                        .focusable()
                        .aria_label(move || {
                            Some(job.with(|j| {
                                if movable() {
                                    format!("{} · {} · Drag or use Alt and the arrow keys", j.prompt, position())
                                } else {
                                    j.prompt.clone()
                                }
                            }))
                        })
                        .on_key_down(move |e| {
                            if !gui::untrack(movable) {
                                return false;
                            }
                            let Some(i) = gui::untrack(index) else {
                                return false;
                            };
                            alt_target(e, i, waiting.with_untracked(Vec::len))
                                .is_some_and(|to| reorder(gui::untrack(id), to))
                        })
                        .on_drag(move |e| {
                            if e.phase == DragPhase::Cancel {
                                anchor.set(None);
                                return;
                            }
                            if e.on_control || !gui::untrack(movable) {
                                return;
                            }
                            if e.phase == DragPhase::Start {
                                anchor.set(Some(e.y));
                                return;
                            }
                            let Some(y) = anchor.get_untracked() else {
                                return;
                            };
                            let delta = e.y - y;
                            if e.phase == DragPhase::Move && delta.abs() > primitives::carousel::CLICK_SLOP {
                                gui::interact::claim_press();
                            }
                            if e.phase == DragPhase::End {
                                anchor.set(None);
                                let Some(from) = gui::untrack(index) else {
                                    return;
                                };
                                let step = crate::observability::parts::round_count(f64::from(
                                    delta.abs() / e.bounds.height.max(1.0),
                                ));
                                let offset = usize::try_from(step).unwrap_or(usize::MAX);
                                let target = if delta < 0.0 {
                                    from.saturating_sub(offset)
                                } else {
                                    from.saturating_add(offset)
                                        .min(waiting.with_untracked(Vec::len).saturating_sub(1))
                                };
                                reorder(gui::untrack(id), target);
                            }
                        })
                        .child(
                            row(8.0)
                                .child(show(
                                    move || job.with(|j| j.thumbnail.is_some()),
                                    move || {
                                        picture(
                                            move || job.with(|j| j.thumbnail.clone()),
                                            || "Job thumbnail".into(),
                                            move || narrow(96.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)),
                                        )
                                        .width(96.0)
                                        .animation(crate::motion::fade_in(0.2))
                                    },
                                ))
                                .child(
                                    col(4.0)
                                        .child(title(move || job.with(|j| j.prompt.clone())))
                                        .child(quiet(c, move || job.with(|j| j.meta.clone())))
                                        .child(status(move || {
                                            job.with(|j| {
                                                data.with(|p| {
                                                    let eta = j
                                                        .eta
                                                        .map(|t| format!(" · {} s left", t.as_secs()))
                                                        .unwrap_or_default();
                                                    format!("{} {}{eta}", p.labels.for_state(j.status), position())
                                                })
                                            })
                                        })),
                                ),
                        )
                        .child(show(
                            move || job.with(|j| j.status == QueueJobStatus::Rendering),
                            move || {
                                shadcn::progress(move || {
                                    job.with(|j| j.progress.map_or(f32::NAN, |p| narrow(unit(p) * 100.0)))
                                })
                                .aria_label(move || Some(job.with(|j| format!("Progress for {}", j.prompt))))
                            },
                        ))
                        .child(show(
                            move || job.with(|j| j.status == QueueJobStatus::Failed),
                            move || {
                                col(0.0).role(Role::Alert).child(quiet(c, move || {
                                    job.with(|j| j.error.clone().unwrap_or_else(|| "Generation failed".into()))
                                }))
                            },
                        ))
                        .child(
                            row(5.0).children(
                                [
                                    QueueAction::Cancel,
                                    QueueAction::Retry,
                                    QueueAction::Remove,
                                    QueueAction::Open,
                                ]
                                .map(|a| {
                                    show(
                                        move || {
                                            job.with(|j| a.fits(j.status)) && data.with(|p| a.callback(p).is_some())
                                        },
                                        move || {
                                            action(
                                                a.name(),
                                                move || a.label().into(),
                                                blocked,
                                                move || {
                                                    if !job.with_untracked(|j| a.fits(j.status)) {
                                                        return;
                                                    }
                                                    if let Some(f) = latest.now(|p| a.callback(p).cloned()) {
                                                        if matches!(a, QueueAction::Cancel | QueueAction::Remove) {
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
                                            )
                                            .aria_label(move || {
                                                Some(job.with(|j| format!("{} {}", a.label(), j.prompt)))
                                            })
                                        },
                                    )
                                }),
                            ),
                        )
                },
            ))
    })
    .into_element()
}

impl QueueJobStatus {
    fn bucket(self) -> u8 {
        match self {
            Self::Rendering => 0,
            Self::Waiting => 1,
            _ => 2,
        }
    }
    fn finished(self) -> bool {
        self.bucket() == 2
    }
}
impl GenerationQueueLabels {
    fn for_state(&self, state: QueueJobStatus) -> &str {
        match state {
            QueueJobStatus::Waiting => &self.waiting,
            QueueJobStatus::Rendering => &self.rendering,
            QueueJobStatus::Done => &self.done,
            QueueJobStatus::Failed => &self.failed,
            QueueJobStatus::Canceled => &self.canceled,
        }
    }
}
#[derive(Clone, Copy)]
enum QueueAction {
    Cancel,
    Retry,
    Remove,
    Open,
}
impl QueueAction {
    fn fits(self, s: QueueJobStatus) -> bool {
        match self {
            Self::Cancel => !s.finished(),
            Self::Retry => s == QueueJobStatus::Failed,
            Self::Remove => s.finished(),
            Self::Open => s == QueueJobStatus::Done,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Cancel => "Cancel",
            Self::Retry => "Retry",
            Self::Remove => "Remove",
            Self::Open => "Open",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Cancel => "generation-queue-cancel",
            Self::Retry => "generation-queue-retry",
            Self::Remove => "generation-queue-remove",
            Self::Open => "generation-queue-open",
        }
    }
    fn callback(self, p: &GenerationQueueProps) -> Option<&gui::Callback<String>> {
        match self {
            Self::Cancel => p.on_cancel.as_ref(),
            Self::Retry => p.on_retry.as_ref(),
            Self::Remove => p.on_remove.as_ref(),
            Self::Open => p.on_open.as_ref(),
        }
    }
}
