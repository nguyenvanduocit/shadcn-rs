//! Ink checklist interaction.

use super::run_check::{button, column, icon_mark, note, row, toggled};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// A stable step in the plan.
pub struct InkChecklistItem {
    /// Step id.
    pub id: String,
    /// Work to perform.
    pub label: String,
    /// Additional detail.
    pub meta: Option<String>,
}
impl InkChecklistItem {
    /// Build a step.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            meta: None,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct InkChecklistProps {
    /// items setting.
    pub items: Vec<InkChecklistItem>,
    /// done setting.
    pub done: Option<Vec<String>>,
    /// default done setting.
    pub default_done: Vec<String>,
    /// on done change setting.
    pub on_done_change: Option<gui::Callback<Vec<String>>>,
    /// title setting.
    pub title: String,
    /// description setting.
    pub description: String,
    /// ink setting.
    pub ink: Option<gui::Color>,
}
impl Default for InkChecklistProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            done: Default::default(),
            default_done: Default::default(),
            on_done_change: None,
            title: "Agent plan".into(),
            description: "".into(),
            ink: Default::default(),
        }
    }
}
impl InkChecklistProps {
    setters!(items: Vec<InkChecklistItem>, done: Option<Vec<String>>, default_done: Vec<String>, title: String, description: String, ink: Option<gui::Color>);
    /// Install the on done change callback.
    #[must_use]
    pub fn on_done_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_done_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the ink checklist.
pub fn ink_checklist<M>(props: impl IntoValue<InkChecklistProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(gui::untrack(move || p.with(|p| p.default_done.clone())));
        let steps = Computed::new(move || {
            p.with(|p| {
                let mut seen = std::collections::HashSet::new();
                p.items
                    .iter()
                    .rev()
                    .filter(|x| seen.insert(x.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let done = Computed::new(move || {
            let candidates = p.with(|p| p.done.clone()).unwrap_or_else(|| local.get());
            steps.with(|steps| {
                let ids = steps
                    .iter()
                    .map(|item| item.id.as_str())
                    .collect::<std::collections::HashSet<_>>();
                let mut seen = std::collections::HashSet::new();
                candidates
                    .into_iter()
                    .filter(|id| ids.contains(id.as_str()) && seen.insert(id.clone()))
                    .collect::<Vec<_>>()
            })
        });
        let rows = Computed::new(move || {
            steps.with(|rows| {
                done.with(|done| {
                    let mut ordered = rows
                        .iter()
                        .map(|x| (x.clone(), done.iter().position(|id| *id == x.id)))
                        .collect::<Vec<_>>();

                    ordered.sort_by_key(|(_, rank)| rank.unwrap_or(usize::MAX));
                    ordered
                })
            })
        });
        let lock = crate::evals::scores_parts::OnePress::new(move || done.get());
        let enabled = move || p.with(|p| p.done.is_none() || p.on_done_change.is_some());
        let toggle = move |id: String| {
            if !enabled() || !steps.with(|x| x.iter().any(|x| x.id == id)) {
                return;
            }
            let mut next = done.get();
            if next.contains(&id) {
                next.retain(|value| *value != id);
            } else {
                next.insert(0, id);
            }
            let (controlled, callback) = source.now(|p| (p.done.is_some(), p.on_done_change.clone()));
            lock.run(|| {
                if !controlled {
                    local.set(next.clone());
                }
                if let Some(f) = callback {
                    let _ = f.call(next);
                }
            });
        };
        column()
            .named("ink-checklist")
            .padding(10.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .child(
                row()
                    .child(
                        text_bound(move || p.with(|p| p.title.clone()))
                            .font_weight(650)
                            .flex_grow(1.0),
                    )
                    .child(
                        note(move || format!("{} of {} done", done.with(Vec::len), steps.with(Vec::len)))
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                    ),
            )
            .child(note(move || p.with(|p| p.description.clone())))
            .child(crate::commerce::parts::windowed(
                42.0,
                336.0,
                rows,
                |(item, _)| item.id.clone(),
                move |row| {
                    let checked = move || row.with(|x| x.1.is_some());
                    let (start, tick) = super::run_check::phase(checked, Duration::from_millis(900), |_, next| *next);
                    let phase = move || {
                        start
                            .get()
                            .filter(|_| !crate::motion::reduced())
                            .map_or(0.9, |at| tick.get().saturating_sub(at).as_secs_f32())
                    };
                    let ink = move || p.with(|p| p.ink).unwrap_or_else(|| c.get().accent);
                    button(
                        "ink-checklist-step",
                        move || row.with(|x| x.0.label.clone()),
                        move || toggle(row.with(|x| x.0.id.clone())),
                    )
                    .role(Role::Checkbox)
                    .aria_checked(move || toggled(checked()))
                    .aria_description(move || row.with(|x| x.0.meta.clone().unwrap_or_default()))
                    .unavailable(move || !enabled())
                    .height(42.0)
                    .width(pct(100.0))
                    .justify_content(Justify::Start)
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .padding_left(32.0)
                    .text_color(move || if checked() { c.get().fg_muted } else { c.get().fg })
                    .child(
                        div()
                            .aria_hidden(true)
                            .inert(true)
                            .width(18.0)
                            .height(18.0)
                            .position(Position::Absolute)
                            .left(6.0)
                            .border(1.0)
                            .border_color(ink)
                            .radius(4.0)
                            .overflow(Overflow::Hidden)
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .bottom(0.0)
                                    .left(0.0)
                                    .right(0.0)
                                    .height(move || {
                                        pct(if checked() {
                                            (phase() / 0.90).min(1.0) * 100.0
                                        } else {
                                            0.0
                                        })
                                    })
                                    .background(ink),
                            )
                            .child(show(checked, move || {
                                icon_mark(Icon::Check, 14.0)
                                    .position(Position::Relative)
                                    .text_color(move || c.get().accent_fg)
                            })),
                    )
                    .child(show(checked, move || {
                        div()
                            .aria_hidden(true)
                            .inert(true)
                            .height(1.0)
                            .background(ink)
                            .position(Position::Absolute)
                            .left(30.0)
                            .top(pct(51.0))
                            .width(move || pct(((phase() - 0.24) / 0.38).clamp(0.0, 1.0) * 40.0))
                    }))
                    .child(note(move || row.with(|x| x.0.meta.clone().unwrap_or_default())))
                    .child(show(checked, move || note(|| "Done".into()).aria_hidden(true)))
                },
            ))
            .into_element()
    })
    .into_element()
}
