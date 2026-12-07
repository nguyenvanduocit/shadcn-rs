//! Spend-limits.
use super::billing_overview::BillingPeriod;
use super::parts::{action, button_label, card, col, fraction, heading, meter, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
use std::time::SystemTime;
/// Whose spending a limit caps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpendLimitKind {
    /// A workspace member's.
    #[default]
    Member,
    /// An agent's.
    Agent,
}
/// What happens at the cap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpendAtCap {
    /// Spending stops.
    #[default]
    Pause,
    /// Admins are told; spending goes on.
    Alert,
    /// Each further spend waits for approval.
    Approve,
}
/// One spend limit.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpendLimit {
    /// Its stable id.
    pub id: String,
    /// Whose spending it caps (a name).
    pub name: String,
    /// A member or an agent.
    pub kind: SpendLimitKind,
    /// A quiet line under the name.
    pub detail: Option<String>,
    /// What is spent this period.
    pub spent: f64,
    /// The cap; none is uncapped.
    pub cap: Option<f64>,
    /// What happens at the cap.
    pub at_cap: SpendAtCap,
}

impl SpendLimit {
    setters!(id: String, name: String, kind: SpendLimitKind, detail: Option<String>, spent: f64, cap: Option<f64>, at_cap: SpendAtCap);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpendLimitsLabels {
    /// The heading.
    pub title: String,
    /// The warning when the caps add up past the budget.
    pub over_budget: String,
}
impl Default for SpendLimitsLabels {
    fn default() -> Self {
        Self {
            title: "Spend limits".into(),
            over_budget: "Limits add up to more than the workspace budget.".into(),
        }
    }
}
impl SpendLimitsLabels {
    setters!(title: String, over_budget: String);
}
/// Options and live data for spend-limits.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpendLimitsProps {
    /// The limits.
    pub limits: Vec<SpendLimit>,
    /// The current billing period.
    pub period: Option<BillingPeriod>,
    /// The workspace's budget for the period.
    pub budget: Option<f64>,
    /// The currency's code.
    pub currency: String,
    /// The locale amounts are written in.
    pub locale: String,
    /// The time the period is judged at; none reads the clock.
    pub now: Option<SystemTime>,
    /// Its words.
    pub labels: SpendLimitsLabels,
    /// Called with a limit's id and its new cap (none uncaps it).
    pub on_cap_change: Option<gui::Callback<(String, Option<f64>)>>,
    /// Called with a limit's id and what now happens at its cap.
    pub on_at_cap_change: Option<gui::Callback<(String, SpendAtCap)>>,
}
impl Default for SpendLimitsProps {
    fn default() -> Self {
        Self {
            limits: Default::default(),
            period: Default::default(),
            budget: Default::default(),
            currency: "USD".into(),
            locale: Default::default(),
            now: Default::default(),
            labels: Default::default(),
            on_cap_change: Default::default(),
            on_at_cap_change: Default::default(),
        }
    }
}
impl SpendLimitsProps {
    setters!(limits: Vec<SpendLimit>, period: Option<BillingPeriod>, budget: Option<f64>, currency: String, locale: String, now: Option<SystemTime>, labels: SpendLimitsLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_cap_change(mut self, f: impl Fn((String, Option<f64>)) + 'static) -> Self {
        self.on_cap_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_at_cap_change(mut self, f: impl Fn((String, SpendAtCap)) + 'static) -> Self {
        self.on_at_cap_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the spend-limits.
pub fn spend_limits<M>(props: impl IntoValue<SpendLimitsProps, M>) -> Element {
    let props: Value<SpendLimitsProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let kind = Signal::new(SpendLimitKind::Member);
        let rows = Computed::new(move || {
            data.with(|p| {
                p.limits
                    .iter()
                    .filter(|r| r.kind == kind.get())
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let money = move |v| data.with(|p| crate::generative_ui::parts::format_money_exact(v, &p.currency));
        card("spend-limits")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(crate::observability::parts::segmented(
                c,
                "spend-limits-kind",
                "Limit owner",
                vec![("Members", SpendLimitKind::Member), ("Agents", SpendLimitKind::Agent)],
                move || kind.get(),
                move |k| kind.set(k),
            ))
            .child(show(
                move || {
                    data.with(|p| {
                        p.budget
                            .is_some_and(|b| p.limits.iter().filter_map(|l| l.cap).sum::<f64>() > b)
                    })
                },
                move || {
                    col(0.0)
                        .role(Role::Status)
                        .child(quiet(c, move || data.with(|p| p.labels.over_budget.clone())))
                },
            ))
            .child(windowed(
                94.0,
                400.0,
                rows,
                |r| r.id.clone(),
                move |r| {
                    let editing = Signal::new(false);
                    let draft = Signal::new(String::new());
                    let error = Signal::new(false);
                    let cap = move || r.with(|r| r.cap.map_or_else(|| "No limit".into(), money));
                    let save = move || {
                        let text = draft.get_untracked();
                        let value = if text.trim().is_empty() {
                            None
                        } else {
                            match text.trim().parse::<f64>() {
                                Ok(v) if v.is_finite() && v > 0.0 => Some(v),
                                _ => {
                                    error.set(true);
                                    return;
                                }
                            }
                        };
                        editing.set(false);
                        if let Some(f) = latest.now(|p| p.on_cap_change.clone()) {
                            f.call((r.with_untracked(|r| r.id.clone()), value));
                        }
                    };
                    col(5.0)
                        .child(heading(move || r.with(|r| r.name.clone())))
                        .child(quiet(c, move || r.with(|r| r.detail.clone().unwrap_or_default())))
                        .child(quiet(c, move || {
                            r.with(|r| format!("{} spent · {}", money(r.spent), cap()))
                        }))
                        .child(meter(
                            move || r.with(|r| r.name.clone()),
                            move || r.with(|r| fraction(r.spent, r.cap.unwrap_or_default())),
                        ))
                        .child(show(
                            move || r.with(|r| r.cap.is_some_and(|cap| r.spent >= cap && cap > 0.0)),
                            move || col(0.0).role(Role::Status).child(quiet(c, || "Limit reached".into())),
                        ))
                        .child(show(
                            move || !editing.get() && data.with(|p| p.on_cap_change.is_some()),
                            move || {
                                button_label("spend-limits-edit", move || {
                                    r.with(|r| format!("Edit {} limit · {}", r.name, cap()))
                                })
                                .on_click(move |_| {
                                    draft.set(r.with_untracked(|r| r.cap.map(|n| n.to_string()).unwrap_or_default()));
                                    error.set(false);
                                    editing.set(true);
                                })
                            },
                        ))
                        .child(show(
                            move || editing.get() && data.with(|p| p.on_cap_change.is_some()),
                            move || {
                                row(6.0)
                                    .child(shadcn::input().model(draft).placeholder("Blank for no limit").map(
                                        move |i| {
                                            i.on_key_down(move |e| match e.key {
                                                gui::Key::Named(gui::NamedKey::Enter) => {
                                                    save();
                                                    true
                                                }
                                                gui::Key::Named(gui::NamedKey::Escape) => {
                                                    editing.set(false);
                                                    true
                                                }
                                                _ => false,
                                            })
                                        },
                                    ))
                                    .child(action("spend-limits-save", "Save", save))
                                    .child(action("spend-limits-cancel", "Cancel", move || editing.set(false)))
                                    .child(show(
                                        move || error.get(),
                                        move || quiet(c, || "Enter a positive amount.".into()),
                                    ))
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.on_at_cap_change.is_some()),
                            move || {
                                crate::observability::parts::segmented(
                                    c,
                                    "spend-limits-at-cap",
                                    "At the limit",
                                    vec![
                                        ("Pause", SpendAtCap::Pause),
                                        ("Alert", SpendAtCap::Alert),
                                        ("Approve", SpendAtCap::Approve),
                                    ],
                                    move || r.with(|r| r.at_cap),
                                    move |mode| {
                                        if let Some(f) = latest.now(|p| p.on_at_cap_change.clone()) {
                                            f.call((r.with_untracked(|r| r.id.clone()), mode));
                                        }
                                    },
                                )
                            },
                        ))
                },
            ))
    })
    .into_element()
}
