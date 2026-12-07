//! Audit-log.
use super::parts::{action, button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Signal, Toggled};
/// Who or what acted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AuditActorKind {
    /// A workspace member.
    #[default]
    Member,
    /// An agent.
    Agent,
    /// An API key.
    Key,
    /// The system itself.
    System,
}
/// The actor of an audit event.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditActor {
    /// Who or what it is.
    pub kind: AuditActorKind,
    /// Its name.
    pub name: String,
    /// The member an agent or key acted for.
    pub on_behalf_of: Option<String>,
}

impl AuditActor {
    setters!(kind: AuditActorKind, name: String, on_behalf_of: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditChange {
    /// The setting that changed.
    pub field: String,
    /// Its value before.
    pub from: String,
    /// Its value after.
    pub to: String,
}

impl AuditChange {
    setters!(field: String, from: String, to: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditCategory {
    /// Its stable id.
    pub id: String,
    /// Its name in the filter.
    pub label: String,
}

impl AuditCategory {
    setters!(id: String, label: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditEvent {
    /// Its stable id.
    pub id: String,
    /// When it happened, `YYYY-MM-DDTHH:MM`.
    pub at: String,
    /// Who or what acted.
    pub actor: AuditActor,
    /// The action's code (`key.revoke`).
    pub action: String,
    /// What happened, in words.
    pub summary: String,
    /// The id of its category.
    pub category: String,
    /// The address it came from.
    pub ip: Option<String>,
    /// Where it came from.
    pub location: Option<String>,
    /// The settings it changed.
    pub changes: Vec<AuditChange>,
}

impl AuditEvent {
    setters!(id: String, at: String, actor: AuditActor, action: String, summary: String, category: String, ip: Option<String>, location: Option<String>, changes: Vec<AuditChange>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditLogLabels {
    /// The heading.
    pub title: String,
    /// What it says with no events.
    pub empty: String,
}
impl Default for AuditLogLabels {
    fn default() -> Self {
        Self {
            title: "Audit log".into(),
            empty: "No audit events".into(),
        }
    }
}
impl AuditLogLabels {
    setters!(title: String, empty: String);
}
/// Options and live data for audit-log.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuditLogProps {
    /// The events, newest first.
    pub events: Vec<AuditEvent>,
    /// The categories to filter by.
    pub categories: Vec<AuditCategory>,
    /// Whether older events can be loaded.
    pub has_more: bool,
    /// Whether older events are loading.
    pub loading_more: bool,
    /// The time relative times are judged at, `YYYY-MM-DDTHH:MM`.
    pub now: Option<String>,
    /// The locale times are written in.
    pub locale: String,
    /// Its words.
    pub labels: AuditLogLabels,
    /// Load older events.
    pub on_load_more: Option<gui::Callback<()>>,
    /// Called with the shown events to export.
    pub on_export: Option<gui::Callback<Vec<AuditEvent>>>,
    /// Called with the shown events as CSV.
    pub on_export_csv: Option<gui::Callback<String>>,
}

impl AuditLogProps {
    setters!(events: Vec<AuditEvent>, categories: Vec<AuditCategory>, has_more: bool, loading_more: bool, now: Option<String>, locale: String, labels: AuditLogLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_load_more(mut self, f: impl Fn() + 'static) -> Self {
        self.on_load_more = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_export(mut self, f: impl Fn(Vec<AuditEvent>) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_export_csv(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_export_csv = Some(gui::Callback::new(f));
        self
    }
}
/// Build the audit-log.
pub fn audit_log<M>(props: impl IntoValue<AuditLogProps, M>) -> Element {
    let props: Value<AuditLogProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let actor = Signal::new(None::<AuditActorKind>);
        let categories = Computed::new(move || data.with(|p| p.categories.clone()));
        let category = Signal::new(None::<String>);
        let rows = Computed::new(move || {
            data.with(|p| {
                let selected = category.get();
                let kind = actor.get();
                let mut events = p
                    .events
                    .iter()
                    .filter(|e| {
                        selected.as_ref().is_none_or(|s| s == &e.category) && kind.is_none_or(|k| k == e.actor.kind)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                events.sort_by(|a, b| b.at.cmp(&a.at));
                events
            })
        });
        let guard = crate::evals::scores_parts::OnePress::new(move || {
            data.with(|p| (p.loading_more, p.events.last().map(|e| e.id.clone())))
        });
        card("audit-log")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(crate::observability::parts::segmented(
                c,
                "audit-log-actor",
                "Actor",
                vec![
                    ("All", None),
                    ("Members", Some(AuditActorKind::Member)),
                    ("Agents", Some(AuditActorKind::Agent)),
                    ("Keys", Some(AuditActorKind::Key)),
                    ("System", Some(AuditActorKind::System)),
                ],
                move || actor.get(),
                move |a| actor.set(a),
            ))
            .child(windowed(
                34.0,
                135.0,
                categories,
                |c| c.id.clone(),
                move |cat| {
                    button_label("audit-log-category", move || cat.with(|c| c.label.clone()))
                        .aria_pressed(move || {
                            Some(if category.with(|s| cat.with(|c| s.as_ref() == Some(&c.id))) {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                        .on_click(move |_| {
                            let id = cat.with_untracked(|c| c.id.clone());
                            category.set((!category.with_untracked(|s| s.as_ref() == Some(&id))).then_some(id));
                        })
                },
            ))
            .child(show(
                move || rows.with(Vec::is_empty),
                move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(windowed(
                62.0,
                370.0,
                rows,
                |e| e.id.clone(),
                move |e| {
                    let expanded = Signal::new(false);
                    let changes = Computed::new(move || e.with(|e| e.changes.clone()));
                    col(5.0)
                        .child(quiet(c, move || e.with(|e| format!("{} · {:?}", e.at, e.actor.kind))))
                        .child(
                            button_label("audit-log-event", move || {
                                e.with(|e| format!("{} {}", e.actor.name, e.summary))
                            })
                            .aria_expanded(move || Some(expanded.get()))
                            .on_click(move |_| expanded.set(!expanded.get_untracked())),
                        )
                        .child(show(
                            move || expanded.get(),
                            move || {
                                col(5.0)
                                    .child(quiet(c, move || {
                                        e.with(|e| {
                                            [e.actor.on_behalf_of.clone(), e.ip.clone(), e.location.clone()]
                                                .into_iter()
                                                .flatten()
                                                .collect::<Vec<_>>()
                                                .join(" · ")
                                        })
                                    }))
                                    .child(windowed(
                                        34.0,
                                        165.0,
                                        changes,
                                        |c| c.field.clone(),
                                        move |change| {
                                            col(0.0).child(quiet(c, move || {
                                                change.with(|c| format!("{} · {} → {}", c.field, c.from, c.to))
                                            }))
                                        },
                                    ))
                            },
                        ))
                },
            ))
            .child(
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.has_more && p.on_load_more.is_some()),
                        move || {
                            button_label("audit-log-load-more", move || {
                                data.with(|p| {
                                    if p.loading_more {
                                        "Loading…".into()
                                    } else {
                                        "Load older events".into()
                                    }
                                })
                            })
                            .disabled(move || data.with(|p| p.loading_more))
                            .on_click(move |_| {
                                if let Some(f) = latest.now(|p| p.on_load_more.clone()) {
                                    guard.run(|| {
                                        f.call(());
                                    });
                                }
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_export.is_some() || p.on_export_csv.is_some()),
                        move || {
                            action("audit-log-export", "Export CSV", move || {
                                let events = rows.get_untracked();
                                if let Some(f) = latest.now(|p| p.on_export.clone()) {
                                    f.call(events);
                                } else if let Some(f) = latest.now(|p| p.on_export_csv.clone()) {
                                    f.call(audit_csv(&events));
                                }
                            })
                        },
                    )),
            )
    })
    .into_element()
}

/// Serialize the supplied, already-filtered events for spreadsheet import.
#[must_use]
pub fn audit_csv(events: &[AuditEvent]) -> String {
    fn cell(s: &str) -> String {
        let prefix = if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
            "'"
        } else {
            ""
        };
        format!("\"{prefix}{}\"", s.replace('"', "\"\""))
    }
    let mut csv = String::from("id,time,actor,action,summary,category,ip,location\r\n");
    for e in events {
        let row = [
            e.id.as_str(),
            &e.at,
            &e.actor.name,
            &e.action,
            &e.summary,
            &e.category,
            e.ip.as_deref().unwrap_or_default(),
            e.location.as_deref().unwrap_or_default(),
        ]
        .map(cell)
        .join(",");
        csv.push_str(&row);
        csv.push_str("\r\n");
    }
    csv
}
