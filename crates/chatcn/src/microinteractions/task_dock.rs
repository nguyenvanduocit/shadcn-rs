//! Task dock interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{button, column, icon_mark, note, phase, row};
use super::swipe_reply::{MicrointeractionContent, fraction};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Signal, text_bound};
use std::time::Duration;

/// Task displayed in its card and dock tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskDockTask {
    /// Full task title.
    pub title: String,
    /// Optional short dock label.
    pub short: Option<String>,
    /// Current detail line.
    pub detail: Option<String>,
    /// Completed fraction.
    pub progress: f64,
    /// Current run status.
    pub status: RunCheckStatus,
}
impl TaskDockTask {
    setters!(title:String,short:Option<String>,detail:Option<String>,progress:f64,status:RunCheckStatus);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct TaskDockProps {
    /// task setting.
    pub task: TaskDockTask,
    /// docked setting.
    pub docked: Option<bool>,
    /// default docked setting.
    pub default_docked: bool,
    /// on docked change setting.
    pub on_docked_change: Option<gui::Callback<bool>>,
    /// children setting.
    pub children: Option<MicrointeractionContent>,
}
impl Default for TaskDockProps {
    fn default() -> Self {
        Self {
            task: Default::default(),
            docked: Default::default(),
            default_docked: Default::default(),
            on_docked_change: None,
            children: Default::default(),
        }
    }
}
impl TaskDockProps {
    setters!(task: TaskDockTask, docked: Option<bool>, default_docked: bool, children: Option<MicrointeractionContent>);
    /// Install the on docked change callback.
    #[must_use]
    pub fn on_docked_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_docked_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the task dock.
pub fn task_dock<M>(props: impl IntoValue<TaskDockProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_docked)));
        let docked = move || p.with(|p| p.docked).unwrap_or_else(|| own.get());
        let change = move |next| {
            if source.now(|p| p.docked.is_none()) {
                own.set(next);
            }
            if let Some(f) = source.now(|p| p.on_docked_change.clone()) {
                let _ = f.call(next);
            }
        };
        let (at, tick) = phase(docked, Duration::from_millis(420), |_, _| true);
        let t = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                at.get().map_or(1.0, |at| {
                    crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.42).min(1.0))
                })
            }
        };
        let title = move || p.with(|p| p.task.title.clone());
        let progress = move || p.with(|p| fraction(p.task.progress));
        let status = move || p.with(|p| p.task.status);
        let label = move || p.with(|p| format!("Restore {} · {:.0}%", p.task.title, progress() * 100.0));
        column()
            .named("task-dock")
            .child(
                column()
                    .named("task-dock-card")
                    .display(move || if docked() { Display::None } else { Display::Flex })
                    .aria_hidden(docked)
                    .inert(docked)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .padding(12.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().card)
                    .opacity(t)
                    .scale(move || 0.92 + 0.08 * t())
                    .child(
                        row()
                            .child(run_check(move || RunCheckProps::default().status(status())))
                            .child(text_bound(title).font_weight(650))
                            .child(button("task-dock-minimise", || "Minimise".into(), move || change(true))),
                    )
                    .child(note(move || p.with(|p| p.task.detail.clone().unwrap_or_default())))
                    .child(dynamic_view(
                        move || p.with(|p| p.children.clone()),
                        |child| child.as_ref().map(MicrointeractionContent::render),
                    )),
            )
            .child(show(docked, move || {
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("task-dock-tab")
                    .aria_label(label)
                    .scale(move || 0.82 + 0.18 * t())
                    .opacity(t)
                    .child(
                        row()
                            .child(
                                show(
                                    move || status() == RunCheckStatus::Done,
                                    || icon_mark(Icon::Check, 16.0),
                                )
                                .or_else(move || {
                                    crate::data::parts::canvas(move || {
                                        vec![
                                            gui::Path::circle(9.0, 9.0, 7.0).stroke(c.get().border, 1.5),
                                            crate::agents::parts::arc(9.0, 9.0, 7.0, 0.0, progress())
                                                .stroke(c.get().accent, 1.5),
                                        ]
                                    })
                                    .size(18.0)
                                    .aria_hidden(true)
                                }),
                            )
                            .child(text_bound(move || {
                                p.with(|p| p.task.short.clone().unwrap_or_else(|| p.task.title.clone()))
                            })),
                    )
                    .on_click(move |_| change(false))
            }))
            .into_element()
    })
    .into_element()
}
