//! Agent-permissions-matrix.
use super::connectors::ConnectorPermission;
use super::parts::{action, button_label, card, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::Signal;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use std::collections::BTreeMap;
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct MatrixTool {
    /// Its stable id.
    pub id: String,
    /// Its name as the agent calls it.
    pub name: String,
    /// Its name for people, in place of `name`.
    pub label: Option<String>,
    /// The group it is listed under.
    pub group: Option<String>,
    /// How risky it is, as written (`writes data`).
    pub risk: Option<String>,
}

impl MatrixTool {
    setters!(id: String, name: String, label: Option<String>, group: Option<String>, risk: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct MatrixColumn {
    /// Its stable id.
    pub id: String,
    /// Its heading (an agent or an environment).
    pub label: String,
    /// The line under its heading.
    pub description: Option<String>,
}

impl MatrixColumn {
    setters!(id: String, label: String, description: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentPermissionsMatrixLabels {
    /// The matrix's heading.
    pub title: String,
}
impl Default for AgentPermissionsMatrixLabels {
    fn default() -> Self {
        Self {
            title: "Agent permissions".into(),
        }
    }
}
impl AgentPermissionsMatrixLabels {
    setters!(title: String);
}
/// The permission of each (tool id, column id) cell; a missing cell asks.
pub type PermissionMatrix = BTreeMap<(String, String), ConnectorPermission>;
#[derive(Clone, Debug, Default, PartialEq)]
struct MatrixCell {
    tool: MatrixTool,
    column: MatrixColumn,
}

/// Options and live data for agent-permissions-matrix.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentPermissionsMatrixProps {
    /// The rows: tools.
    pub tools: Vec<MatrixTool>,
    /// The columns: agents or environments.
    pub columns: Vec<MatrixColumn>,
    /// The saved permissions.
    pub value: PermissionMatrix,
    /// Its words.
    pub labels: AgentPermissionsMatrixLabels,
    /// Called with the draft as it changes.
    pub on_draft_change: Option<gui::Callback<PermissionMatrix>>,
    /// Called with the draft to save.
    pub on_save: Option<gui::Callback<PermissionMatrix>>,
}

impl AgentPermissionsMatrixProps {
    setters!(tools: Vec<MatrixTool>, columns: Vec<MatrixColumn>, value: PermissionMatrix, labels: AgentPermissionsMatrixLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_draft_change(mut self, f: impl Fn(PermissionMatrix) + 'static) -> Self {
        self.on_draft_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_save(mut self, f: impl Fn(PermissionMatrix) + 'static) -> Self {
        self.on_save = Some(gui::Callback::new(f));
        self
    }
}
/// Build the agent-permissions-matrix.
pub fn agent_permissions_matrix<M>(props: impl IntoValue<AgentPermissionsMatrixProps, M>) -> Element {
    let props: Value<AgentPermissionsMatrixProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let saved = Computed::new(move || data.with(|p| p.value.clone()));
        let draft = Signal::new(saved.get_untracked());
        let _sync = gui::watch(
            move || saved.get(),
            move |new, old| {
                let mut edited = new.clone();
                draft.with_untracked(|d| {
                    for (key, value) in d {
                        if old.get(key) != Some(value) {
                            edited.insert(key.clone(), *value);
                        }
                    }
                });
                draft.set(edited);
            },
        );
        let cells = Computed::new(move || {
            data.with(|p| {
                let mut tools = p.tools.clone();
                tools.sort_by(|a, b| a.group.cmp(&b.group));
                tools
                    .iter()
                    .flat_map(|t| {
                        p.columns.iter().map(move |column| MatrixCell {
                            tool: t.clone(),
                            column: column.clone(),
                        })
                    })
                    .collect::<Vec<_>>()
            })
        });
        let change = move |key: (String, String), permission: ConnectorPermission| {
            let mut next = draft.get_untracked();
            next.insert(key, permission);
            draft.set(next.clone());
            if let Some(f) = latest.now(|p| p.on_draft_change.clone()) {
                f.call(next);
            }
        };
        card("agent-permissions-matrix")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(windowed(
                36.0,
                420.0,
                cells,
                |cell| format!("{}:{}{}", cell.tool.id.len(), cell.tool.id, cell.column.id),
                move |cell| {
                    let read = move || {
                        cell.with(|v| {
                            draft.with(|d| {
                                d.get(&(v.tool.id.clone(), v.column.id.clone()))
                                    .copied()
                                    .unwrap_or_default()
                            })
                        })
                    };
                    let next = move |requested: Option<ConnectorPermission>| {
                        let key = cell.with_untracked(|v| (v.tool.id.clone(), v.column.id.clone()));
                        let value = requested.unwrap_or_else(|| match gui::untrack(read) {
                            ConnectorPermission::Allow => ConnectorPermission::Ask,
                            ConnectorPermission::Ask => ConnectorPermission::Deny,
                            ConnectorPermission::Deny => ConnectorPermission::Allow,
                        });
                        change(key, value);
                    };
                    row(8.0)
                        .child(quiet(c, move || {
                            cell.with(|v| {
                                format!(
                                    "{} · {}",
                                    v.tool.label.as_deref().unwrap_or(&v.tool.name),
                                    v.column.label
                                )
                            })
                        }))
                        .child(
                            button_label("agent-permissions-matrix-cell", move || {
                                match read() {
                                    ConnectorPermission::Allow => "Allow",
                                    ConnectorPermission::Ask => "Ask",
                                    ConnectorPermission::Deny => "Deny",
                                }
                                .into()
                            })
                            .aria_label(move || {
                                Some(cell.with(|v| format!("{} for {}: {:?}", v.tool.name, v.column.label, read())))
                            })
                            .disabled(move || data.with(|p| p.on_save.is_none() && p.on_draft_change.is_none()))
                            .on_click(move |_| next(None))
                            .on_key_down(move |e| {
                                let mode = match e.text.as_deref() {
                                    Some("y" | "Y") => ConnectorPermission::Allow,
                                    Some("a" | "A") => ConnectorPermission::Ask,
                                    Some("n" | "N") => ConnectorPermission::Deny,
                                    _ => return false,
                                };
                                next(Some(mode));
                                true
                            }),
                        )
                },
            ))
            .child(
                action("agent-permissions-matrix-save", "Save permissions", move || {
                    if let Some(f) = latest.now(|p| p.on_save.clone()) {
                        f.call(draft.get_untracked());
                    }
                })
                .disabled(move || draft.get() == saved.get() || data.with(|p| p.on_save.is_none())),
            )
    })
    .into_element()
}
