//! Subagent bud interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{column, note, phase, row};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::time::Duration;

/// One agent in the delegation tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentBudAgent {
    /// Agent identity.
    pub id: String,
    /// Visible name or task.
    pub title: String,
    /// Optional current step.
    pub detail: Option<String>,
    /// Current status.
    pub status: RunCheckStatus,
}
impl SubagentBudAgent {
    /// Add an agent with a stable identity.
    pub fn new(id: impl Into<String>, title: impl Into<String>, status: RunCheckStatus) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            status,
        }
    }
    setters!(detail:Option<String>,status:RunCheckStatus);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SubagentBudProps {
    /// parent setting.
    pub parent: SubagentBudAgent,
    /// agents setting.
    pub agents: Vec<SubagentBudAgent>,
}
impl Default for SubagentBudProps {
    fn default() -> Self {
        Self {
            parent: Default::default(),
            agents: Default::default(),
        }
    }
}
impl SubagentBudProps {
    setters!(parent: SubagentBudAgent, agents: Vec<SubagentBudAgent>);
}

/// Build the subagent bud.
pub fn subagent_bud<M>(props: impl IntoValue<SubagentBudProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let set = Computed::new(move || p.with(|p| p.agents.clone()));
        let ids = move || set.with(|rows| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>());
        let arrived = Signal::new(Vec::<String>::new());
        let _new = gui::watch(ids, move |new, old| {
            let old = old.iter().collect::<std::collections::BTreeSet<_>>();
            arrived.set(new.iter().filter(|id| !old.contains(id)).cloned().collect());
        });
        let (at, tick) = phase(ids, Duration::from_millis(480), |old, new| {
            new.iter().any(|id| !old.contains(id))
        });
        let reveal = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                at.get().map_or(1.0, |at| {
                    crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.48).clamp(0.0, 1.0))
                })
            }
        };
        let card = move |agent: Computed<SubagentBudAgent>| {
            row()
                .padding(7.0)
                .radius(move || c.get().radius.sm)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .child(run_check(move || {
                    RunCheckProps::default().status(agent.with(|a| a.status))
                }))
                .child(
                    column()
                        .gap(2.0)
                        .child(text_bound(move || agent.with(|a| a.title.clone())).font_weight(600))
                        .child(note(move || agent.with(|a| a.detail.clone().unwrap_or_default()))),
                )
        };
        column()
            .named("subagent-bud")
            .child(
                card(Computed::new(move || p.with(|p| p.parent.clone())))
                    .scale(move || 1.0 - 0.03 * (reveal() * std::f32::consts::PI).sin()),
            )
            .child(
                column()
                    .role(Role::List)
                    .aria_label("Subagents")
                    .padding_left(14.0)
                    .border_left(1.0)
                    .border_color(move || c.get().border)
                    .child(crate::commerce::parts::windowed(
                        49.0,
                        280.0,
                        set,
                        |a| a.id.clone(),
                        move |item| {
                            let bud = move || {
                                if arrived.with(|ids| ids.contains(&item.with(|a| a.id.clone()))) {
                                    reveal()
                                } else {
                                    1.0
                                }
                            };
                            row()
                                .role(Role::ListItem)
                                .gap(5.0)
                                .child(
                                    div()
                                        .width(move || 13.0 * bud())
                                        .height(2.0)
                                        .background(move || c.get().accent)
                                        .aria_hidden(true),
                                )
                                .child(card(item).opacity(bud).scale(move || 0.77 + 0.23 * bud()))
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
