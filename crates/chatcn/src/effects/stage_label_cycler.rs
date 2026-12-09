//! Roll through real pipeline stages and announce their outcomes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::text_roll::{TextRollProps, text_roll};
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, each, show};
use gui::{Icon, Live, div, icon, text_bound};
use shadcn::ShimmerExt;

/// Pipeline state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageCyclerStatus {
    /// Processing an active stage.
    #[default]
    Running,
    /// Pipeline finished.
    Done,
    /// Pipeline stopped with a failure.
    Error,
}
/// Supplemental progress treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageSteps {
    /// Stage index and total.
    #[default]
    Count,
    /// A segment for each stage.
    Segments,
    /// Index and segments together.
    Both,
    /// Just the active label.
    None,
}

/// Inputs to [stage_label_cycler].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct StageLabelCyclerProps {
    /// stages.
    pub stages: Vec<String>,
    /// current.
    pub current: usize,
    /// status.
    pub status: StageCyclerStatus,
    /// done label.
    pub done_label: String,
    /// error label.
    pub error_label: Option<String>,
    /// steps.
    pub steps: StageSteps,
    /// duration ms.
    pub duration_ms: u16,
}

impl Default for StageLabelCyclerProps {
    fn default() -> Self {
        Self {
            stages: Default::default(),
            current: Default::default(),
            status: Default::default(),
            done_label: "Done".into(),
            error_label: Default::default(),
            steps: Default::default(),
            duration_ms: 240,
        }
    }
}

impl StageLabelCyclerProps {
    /// Set stages.
    #[must_use]
    pub fn stages(mut self, value: Vec<String>) -> Self {
        self.stages = value;
        self
    }

    /// Set current.
    #[must_use]
    pub fn current(mut self, value: usize) -> Self {
        self.current = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: StageCyclerStatus) -> Self {
        self.status = value;
        self
    }

    /// Set done label.
    #[must_use]
    pub fn done_label(mut self, value: String) -> Self {
        self.done_label = value;
        self
    }

    /// Set error label.
    #[must_use]
    pub fn error_label(mut self, value: Option<String>) -> Self {
        self.error_label = value;
        self
    }

    /// Set steps.
    #[must_use]
    pub fn steps(mut self, value: StageSteps) -> Self {
        self.steps = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }
}

/// Roll through real pipeline stages and announce their outcomes.
pub fn stage_label_cycler<M>(props: impl IntoValue<StageLabelCyclerProps, M>) -> Element {
    let props: Value<StageLabelCyclerProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let len = move || data.with(|p| p.stages.len());
        let index = move || data.with(|p| p.current.min(p.stages.len().saturating_sub(1)));
        let active = move || data.with(|p| p.stages.get(index()).cloned().unwrap_or_else(|| "Working".into()));
        let running = move || data.with(|p| p.status == StageCyclerStatus::Running);
        let label = move || {
            data.with(|p| match p.status {
                StageCyclerStatus::Running => active(),
                StageCyclerStatus::Done => p.done_label.clone(),
                StageCyclerStatus::Error => p
                    .error_label
                    .clone()
                    .unwrap_or_else(|| format!("Stopped while {}", active())),
            })
        };
        row(7.0)
            .named("stage-label-cycler")
            .child(show(
                move || !running(),
                move || {
                    dynamic_view(
                        move || data.with(|p| p.status == StageCyclerStatus::Done),
                        move |done| {
                            icon(if *done { Icon::Check } else { Icon::CircleAlert })
                                .size(15.0)
                                .text_color(move || {
                                    if data.with(|p| p.status == StageCyclerStatus::Done) {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().status.red.fg
                                    }
                                })
                                .aria_hidden(true)
                        },
                    )
                },
            ))
            .child(show(running, move || {
                div().shimmer(crate::motion::shimmer()).child(text_roll(move || {
                    TextRollProps::default()
                        .value(label())
                        .duration_ms(data.with(|p| p.duration_ms))
                }))
            }))
            .child(show(
                move || !running(),
                move || text_bound(label).animation(crate::motion::fade_in(crate::motion::FAST)),
            ))
            .child(show(
                move || {
                    running() && matches!(data.with(|p| p.steps), StageSteps::Count | StageSteps::Both) && len() > 0
                },
                move || {
                    text_bound(move || format!("{} / {}", index().saturating_add(1), len()))
                        .font_family(move || c.mono())
                        .aria_hidden(true)
                },
            ))
            .child(show(
                move || matches!(data.with(|p| p.steps), StageSteps::Segments | StageSteps::Both),
                move || {
                    row(3.0).aria_hidden(true).child(each(
                        move || (0..len()).collect::<Vec<_>>(),
                        |i| *i,
                        move |item| {
                            div()
                                .width(8.0)
                                .height(3.0)
                                .background(move || {
                                    if item.key() <= index() {
                                        c.get().accent
                                    } else {
                                        c.get().border
                                    }
                                })
                                .radius(move || c.get().radius.xs)
                        },
                    ))
                },
            ))
            .child(
                div().aria_live(Live::Polite).child(
                    text_bound(move || {
                        if running() && len() > 0 {
                            format!("Step {} of {}: {}", index().saturating_add(1), len(), label())
                        } else {
                            label()
                        }
                    })
                    .opacity(0.0)
                    .width(0.0)
                    .height(0.0),
                ),
            )
    })
    .into_element()
}
