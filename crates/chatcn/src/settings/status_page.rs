//! Status-page.
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::model_status::{ModelHealth, model_status_dot};
use super::parts::{button_label, card, col, heading, quiet, row, windowed};
use gui::{Role, Signal};
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusDay {
    /// The day, `YYYY-MM-DD`.
    pub date: String,
    /// The worst status it had.
    pub status: ModelHealth,
}

impl StatusDay {
    setters!(date: String, status: ModelHealth);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusComponent {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The group it is listed under.
    pub group: Option<String>,
    /// How it is doing now.
    pub status: ModelHealth,
    /// Its daily history, oldest first.
    pub days: Vec<StatusDay>,
    /// Its latency now, in milliseconds.
    pub latency_ms: Option<u64>,
    /// Its uptime over the history, 0 to 1.
    pub uptime: Option<f64>,
}

impl StatusComponent {
    setters!(id: String, name: String, group: Option<String>, status: ModelHealth, days: Vec<StatusDay>, latency_ms: Option<u64>, uptime: Option<f64>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusUpdate {
    /// When it was posted, as written.
    pub at: String,
    /// The incident's stage (`Investigating`).
    pub stage: String,
    /// What it says.
    pub text: String,
}

impl StatusUpdate {
    setters!(at: String, stage: String, text: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusIncident {
    /// Its stable id.
    pub id: String,
    /// Its heading.
    pub title: String,
    /// How bad it is.
    pub status: ModelHealth,
    /// The ids of the components it affects.
    pub affects: Vec<String>,
    /// Its updates, newest first.
    pub updates: Vec<StatusUpdate>,
    /// Whether it is over.
    pub resolved: bool,
}

impl StatusIncident {
    setters!(id: String, title: String, status: ModelHealth, affects: Vec<String>, updates: Vec<StatusUpdate>, resolved: bool);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusPageLabels {
    /// The summary when all is well.
    pub operational: String,
    /// The summary when something is not.
    pub attention: String,
    /// The heading of resolved incidents.
    pub past: String,
    /// The heading of open incidents.
    pub active: String,
}
impl Default for StatusPageLabels {
    fn default() -> Self {
        Self {
            operational: "All systems operational".into(),
            attention: "Some systems need attention".into(),
            past: "Past incidents".into(),
            active: "Active incidents".into(),
        }
    }
}
impl StatusPageLabels {
    setters!(operational: String, attention: String, past: String, active: String);
}
/// Options and live data for status-page.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusPageProps {
    /// The components.
    pub components: Vec<StatusComponent>,
    /// The incidents.
    pub incidents: Vec<StatusIncident>,
    /// When the status was last checked, as written.
    pub checked_at: Option<String>,
    /// The day the history ends on, `YYYY-MM-DD`.
    pub now: Option<String>,
    /// The locale times are written in.
    pub locale: String,
    /// Its words.
    pub labels: StatusPageLabels,
}

impl StatusPageProps {
    setters!(components: Vec<StatusComponent>, incidents: Vec<StatusIncident>, checked_at: Option<String>, now: Option<String>, locale: String, labels: StatusPageLabels);
}
/// Build the status-page.
pub fn status_page<M>(props: impl IntoValue<StatusPageProps, M>) -> Element {
    let props: Value<StatusPageProps> = props.into_value();
    component(move || {
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let components = Computed::new(move || {
            data.with(|p| {
                let mut rows = p.components.clone();
                rows.sort_by(|a, b| a.group.cmp(&b.group));
                rows
            })
        });
        let past = Signal::new(false);
        let incidents = Computed::new(move || {
            data.with(|p| {
                p.incidents
                    .iter()
                    .filter(|i| i.resolved == past.get())
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        card("status-page")
            .child(
                col(5.0)
                    .role(Role::Status)
                    .child(heading(move || {
                        data.with(|p| {
                            if p.components.iter().any(|c| c.status != ModelHealth::Operational)
                                || p.incidents.iter().any(|i| !i.resolved)
                            {
                                p.labels.attention.clone()
                            } else {
                                p.labels.operational.clone()
                            }
                        })
                    }))
                    .child(quiet(c, move || {
                        data.with(|p| {
                            p.checked_at
                                .as_ref()
                                .map(|at| format!("Checked {at}"))
                                .unwrap_or_default()
                        })
                    })),
            )
            .child(windowed(
                76.0,
                370.0,
                components,
                |r| r.id.clone(),
                move |r| {
                    let days = Computed::new(move || {
                        r.with(|r| {
                            let mut days = r.days.clone();
                            days.sort_by(|a, b| a.date.cmp(&b.date));
                            let start = days.len().saturating_sub(90);
                            days.into_iter().skip(start).collect::<Vec<_>>()
                        })
                    });
                    col(4.0)
                        .child(quiet(c, move || r.with(|r| r.group.clone().unwrap_or_default())))
                        .child(
                            row(6.0)
                                .child(model_status_dot(move || r.with(|r| r.status)))
                                .child(heading(move || {
                                    r.with(|r| format!("{} · {}", r.name, r.status.label()))
                                })),
                        )
                        .child(quiet(c, move || {
                            r.with(|r| {
                                [
                                    r.uptime
                                        .filter(|v| v.is_finite())
                                        .map(|v| format!("{:.2}% uptime", v * 100.0)),
                                    r.latency_ms.map(|v| format!("{v} ms")),
                                ]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(" · ")
                            })
                        }))
                        .child(
                            gui::div()
                                .role(Role::Image)
                                .aria_label(move || {
                                    Some(r.with(|r| match r.uptime {
                                        Some(v) if v.is_finite() => {
                                            format!("Daily availability · {:.2}% uptime", v * 100.0)
                                        }
                                        _ => "Daily availability · uptime unknown".into(),
                                    }))
                                })
                                .child(row(2.0).width(pct(100.0)).child(gui::component::each(
                                    move || days.get(),
                                    |day| day.date.clone(),
                                    move |day| {
                                        let bar = gui::div()
                                            .height(18.0)
                                            .flex_grow(1.0)
                                            .flex_basis(0.0)
                                            .radius(move || c.get().radius.xs)
                                            .background(move || {
                                                let tokens = c.get();
                                                match day.item().status {
                                                    ModelHealth::Operational => tokens.status.green.fg,
                                                    ModelHealth::Degraded => tokens.status.amber.fg,
                                                    ModelHealth::Outage => tokens.status.red.fg,
                                                    ModelHealth::Maintenance => tokens.status.blue.fg,
                                                }
                                            });
                                        let detail = gui::text_bound(move || {
                                            let d = day.item();
                                            format!("{} · {}", d.date, d.status.label())
                                        });
                                        gui::div()
                                            .flex_grow(1.0)
                                            .flex_basis(0.0)
                                            .child(shadcn::tooltip(bar, detail))
                                    },
                                )))
                                .child(quiet(c, move || {
                                    r.with(|r| {
                                        if r.days.is_empty() {
                                            "No daily status reported".into()
                                        } else {
                                            format!(
                                                "{} days reported · {} operational",
                                                r.days.len(),
                                                r.days.iter().filter(|d| d.status == ModelHealth::Operational).count()
                                            )
                                        }
                                    })
                                })),
                        )
                },
            ))
            .child(
                button_label("status-page-past", move || {
                    data.with(|p| {
                        if past.get() {
                            p.labels.active.clone()
                        } else {
                            p.labels.past.clone()
                        }
                    })
                })
                .aria_expanded(move || Some(past.get()))
                .on_click(move |_| past.set(!past.get_untracked())),
            )
            .child(windowed(
                92.0,
                360.0,
                incidents,
                |r| r.id.clone(),
                move |i| {
                    let updates = Computed::new(move || i.with(|i| i.updates.clone()));
                    col(6.0)
                        .child(heading(move || i.with(|i| i.title.clone())))
                        .child(quiet(c, move || {
                            i.with(|i| format!("{} · {}", i.status.label(), i.affects.join(", ")))
                        }))
                        .child(windowed(
                            45.0,
                            200.0,
                            updates,
                            |u| u.at.clone(),
                            move |u| {
                                col(4.0)
                                    .child(heading(move || u.with(|u| format!("{} · {}", u.at, u.stage))))
                                    .child(quiet(c, move || u.with(|u| u.text.clone())))
                            },
                        ))
                },
            ))
    })
    .into_element()
}
