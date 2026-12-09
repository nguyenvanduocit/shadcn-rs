//! Apply to file interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use super::send_morph::{flight_layer, valid_bounds};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::time::Duration;

/// Apply operation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApplyToFileStatus {
    /// Can apply.
    #[default]
    Idle,
    /// Applying the patch.
    Applying,
    /// Applied successfully.
    Applied,
    /// The apply failed.
    Error,
}
/// Labels for an apply action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyToFileLabels {
    /// Ready label.
    pub idle: String,
    /// Pending label.
    pub applying: String,
    /// Success label.
    pub applied: String,
    /// Failure label.
    pub error: String,
}
impl Default for ApplyToFileLabels {
    fn default() -> Self {
        Self {
            idle: "Apply".into(),
            applying: "Applying".into(),
            applied: "Applied".into(),
            error: "Apply failed · Retry".into(),
        }
    }
}
/// A file tab and the patch counts it owns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApplyToFileTabProps {
    /// File name.
    pub name: String,
    /// Added lines.
    pub added: u64,
    /// Removed lines.
    pub removed: u64,
    /// Current editor tab.
    pub active: bool,
}
impl ApplyToFileTabProps {
    setters!(name:String,added:u64,removed:u64,active:bool);
}

/// Draw the target tab independently of the apply action.
pub fn apply_to_file_tab<M>(props: impl IntoValue<ApplyToFileTabProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));
        let c = crate::use_chatcn();
        let counts = move || p.with(|p| (p.added, p.removed));
        let (start, tick) = super::run_check::phase(counts, Duration::from_millis(210), |a, b| a != b);
        row()
            .named("apply-to-file-tab")
            .role(Role::Group)
            .aria_label(move || p.with(|p| format!("{}, {} added, {} removed", p.name, p.added, p.removed)))
            .padding(8.0)
            .radius(move || c.get().radius.md)
            .background(move || {
                if p.with(|p| p.active) {
                    c.get().fill_active
                } else {
                    c.get().card
                }
            })
            .translate_y(move || {
                gui::style::Calc::px(if crate::motion::reduced() {
                    0.0
                } else {
                    start.get().map_or(0.0, |at| {
                        let t = (tick.get().saturating_sub(at).as_secs_f32() / 0.21).clamp(0.0, 1.0);
                        2.0 * (t * std::f32::consts::PI).sin()
                    })
                })
            })
            .child(icon_mark(Icon::FileCode, 14.0))
            .child(text_bound(move || p.with(|p| p.name.clone())))
            .child(
                note(move || p.with(|p| format!("+{}", p.added)))
                    .text_color(move || c.get().status.green.fg)
                    .aria_hidden(true),
            )
            .child(
                note(move || p.with(|p| format!("−{}", p.removed)))
                    .text_color(move || c.get().status.red.fg)
                    .aria_hidden(true),
            )
            .into_element()
    })
    .into_element()
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyToFileProps {
    /// status setting.
    pub status: ApplyToFileStatus,
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// target setting.
    pub target: Option<gui::Bounds>,
    /// preview setting.
    pub preview: String,
    /// tab setting.
    pub tab: Option<ApplyToFileTabProps>,
    /// on apply setting.
    pub on_apply: Option<gui::Callback<()>>,
    /// on undo setting.
    pub on_undo: Option<gui::Callback<()>>,
    /// labels setting.
    pub labels: ApplyToFileLabels,
}
impl Default for ApplyToFileProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            from: Default::default(),
            target: Default::default(),
            preview: "".into(),
            tab: Default::default(),
            on_apply: None,
            on_undo: None,
            labels: Default::default(),
        }
    }
}
impl ApplyToFileProps {
    setters!(status: ApplyToFileStatus, from: Option<gui::Bounds>, target: Option<gui::Bounds>, preview: String, tab: Option<ApplyToFileTabProps>, labels: ApplyToFileLabels);
    /// Install the on apply callback.
    #[must_use]
    pub fn on_apply(mut self, f: impl Fn() + 'static) -> Self {
        self.on_apply = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on undo callback.
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the apply to file.
pub fn apply_to_file<M>(props: impl IntoValue<ApplyToFileProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let state = move || p.with(|p| p.status);
        let c = crate::use_chatcn();
        let busy = crate::evals::scores_parts::OnePress::new(state);
        let visual = Signal::new(None::<(gui::Bounds, gui::Bounds)>);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let _stop = gui::watch(state, {
            let timer = timer.clone();
            move |next, _| {
                if matches!(next, ApplyToFileStatus::Idle | ApplyToFileStatus::Error) {
                    timer.stop();
                    visual.set(None);
                }
            }
        });
        let action = move |undo: bool| {
            let callback = source.now(|p| {
                if undo && p.status == ApplyToFileStatus::Applied {
                    p.on_undo.clone()
                } else if !undo && matches!(p.status, ApplyToFileStatus::Idle | ApplyToFileStatus::Error) {
                    p.on_apply.clone()
                } else {
                    None
                }
            });
            let Some(f) = callback else {
                return;
            };
            if !busy.take() {
                return;
            }
            if !undo
                && pointer_motion()
                && let Some((from, to)) = source
                    .now(|p| p.from.zip(p.target))
                    .filter(|(a, b)| valid_bounds(*a) && valid_bounds(*b))
            {
                visual.set(Some((from, to)));
                timer.start(Duration::from_millis(600), move || visual.set(None));
            }
            let alive = f.call(()).is_some();
            if !alive {
                visual.set(None);
            }
        };
        let label = move || {
            p.with(|p| match p.status {
                ApplyToFileStatus::Idle if busy.held() => p.labels.applying.clone(),
                ApplyToFileStatus::Idle => p.labels.idle.clone(),
                ApplyToFileStatus::Applying => p.labels.applying.clone(),
                ApplyToFileStatus::Applied => p.labels.applied.clone(),
                ApplyToFileStatus::Error => p.labels.error.clone(),
            })
        };
        column()
            .named("apply-to-file")
            .position(Position::Relative)
            .child(show(
                move || p.with(|p| p.tab.is_some()),
                move || apply_to_file_tab(move || p.with(|p| p.tab.clone().unwrap_or_default())),
            ))
            .child(
                row()
                    .child(icon_mark(Icon::FileCode, 16.0).text_color(move || c.get().accent))
                    .child(
                        button("apply-to-file-action", label, move || action(false)).unavailable(move || {
                            busy.held()
                                || p.with(|p| {
                                    p.on_apply.is_none()
                                        || !matches!(p.status, ApplyToFileStatus::Idle | ApplyToFileStatus::Error)
                                })
                        }),
                    )
                    .child(run_check(move || {
                        RunCheckProps::default().status(match state() {
                            ApplyToFileStatus::Idle if busy.held() => RunCheckStatus::Running,
                            ApplyToFileStatus::Idle => RunCheckStatus::Queued,
                            ApplyToFileStatus::Applying => RunCheckStatus::Running,
                            ApplyToFileStatus::Applied => RunCheckStatus::Done,
                            ApplyToFileStatus::Error => RunCheckStatus::Error,
                        })
                    }))
                    .child(show(
                        move || p.with(|p| p.status == ApplyToFileStatus::Applied && p.on_undo.is_some()),
                        move || {
                            button("apply-to-file-undo", || "Undo".into(), move || action(true))
                                .unavailable(move || busy.held())
                        },
                    )),
            )
            .child(show(
                move || state() == ApplyToFileStatus::Error,
                move || note(label).role(Role::Status).aria_live(gui::Live::Polite),
            ))
            .child(show(
                move || visual.get().is_some(),
                move || {
                    visual.get_untracked().map_or_else(div, |(from, to)| {
                        flight_layer(from, to, 600, move || p.with(|p| p.preview.clone()), false)
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
