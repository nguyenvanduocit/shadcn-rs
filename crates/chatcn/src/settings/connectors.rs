//! Connectors.
use super::parts::{action, button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Role, Signal};
/// Where a connector stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConnectorStatus {
    /// It can be connected.
    #[default]
    Available,
    /// It is being connected.
    Connecting,
    /// It is connected.
    Connected,
    /// Its sign-in ran out; it needs signing in again.
    NeedsReauth,
    /// It failed.
    Error,
    /// An admin turned it off.
    Disabled,
}
/// What a connector's tool may do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConnectorPermission {
    /// Ask each time.
    #[default]
    Ask,
    /// Always allowed.
    Allow,
    /// Never allowed.
    Deny,
}
/// One tool a connector offers.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConnectorTool {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it may do.
    pub permission: ConnectorPermission,
}

impl ConnectorTool {
    setters!(id: String, label: String, permission: ConnectorPermission);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct Connector {
    /// Its stable id.
    pub id: String,
    /// The service's name.
    pub name: String,
    /// Where it stands.
    pub status: ConnectorStatus,
    /// What it gives the assistant.
    pub description: Option<String>,
    /// The service's icon.
    pub icon: Option<gui::Icon>,
    /// The category it is filed under.
    pub category: Option<String>,
    /// The account it is connected as.
    pub account: Option<String>,
    /// What went wrong, when it failed.
    pub error: Option<String>,
    /// A note from the workspace admin.
    pub admin_note: Option<String>,
    /// Its tools.
    pub tools: Vec<ConnectorTool>,
}

impl Connector {
    setters!(id: String, name: String, status: ConnectorStatus, description: Option<String>, icon: Option<gui::Icon>, category: Option<String>, account: Option<String>, error: Option<String>, admin_note: Option<String>, tools: Vec<ConnectorTool>);
}
/// Options and live data for connectors.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConnectorsProps {
    /// The connectors.
    pub connectors: Vec<Connector>,
    /// Called with the id of a connector to connect.
    pub on_connect: Option<gui::Callback<String>>,
    /// Called with the id of a connector to sign in again.
    pub on_reconnect: Option<gui::Callback<String>>,
    /// Called with the id of a connector to disconnect.
    pub on_disconnect: Option<gui::Callback<String>>,
    /// Called with a connector's id, a tool's id and the tool's new permission.
    pub on_permission_change: Option<gui::Callback<(String, String, ConnectorPermission)>>,
    /// Called with a connector's id and the permission for all its tools.
    pub on_permission_change_all: Option<gui::Callback<(String, ConnectorPermission)>>,
    /// Whether the directory has a search field.
    pub searchable: bool,
    /// Whether the directory can be filtered.
    pub filterable: bool,
    /// The connector shown open first.
    pub default_expanded: Option<String>,
    /// The header's action (add a custom connector).
    pub action: Option<gui::Callback<()>>,
}
impl Default for ConnectorsProps {
    fn default() -> Self {
        Self {
            connectors: Default::default(),
            on_connect: Default::default(),
            on_reconnect: Default::default(),
            on_disconnect: Default::default(),
            on_permission_change: Default::default(),
            on_permission_change_all: Default::default(),
            searchable: true,
            filterable: true,
            default_expanded: Default::default(),
            action: Default::default(),
        }
    }
}
impl ConnectorsProps {
    setters!(connectors: Vec<Connector>, searchable: bool, filterable: bool, default_expanded: Option<String>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_connect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_connect = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_reconnect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reconnect = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_disconnect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_disconnect = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_permission_change(mut self, f: impl Fn((String, String, ConnectorPermission)) + 'static) -> Self {
        self.on_permission_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_permission_change_all(mut self, f: impl Fn((String, ConnectorPermission)) + 'static) -> Self {
        self.on_permission_change_all = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn action(mut self, f: impl Fn() + 'static) -> Self {
        self.action = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the connectors.
pub fn connectors<M>(props: impl IntoValue<ConnectorsProps, M>) -> Element {
    let props: Value<ConnectorsProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let query = Signal::new(String::new());
        let connected = Signal::new(false);
        let expanded = Signal::new(data.with_untracked(|p| p.default_expanded.clone()));
        let rows = Computed::new(move || {
            data.with(|p| {
                p.connectors
                    .iter()
                    .filter(|r| {
                        (!p.filterable || !connected.get() || r.status == ConnectorStatus::Connected)
                            && (!p.searchable || r.name.to_lowercase().contains(&query.get().to_lowercase()))
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        card("connectors")
            .child(heading(|| "Connectors".into()))
            .child(
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.searchable),
                        move || {
                            shadcn::input()
                                .model(query)
                                .placeholder("Search connectors")
                                .map(move |v| {
                                    v.on_key_down(move |e| {
                                        if e.key == gui::Key::Named(gui::NamedKey::Escape) {
                                            query.set(String::new());
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.filterable),
                        move || {
                            button_label("connectors-filter", move || {
                                if connected.get() {
                                    "Show all".into()
                                } else {
                                    "Connected only".into()
                                }
                            })
                            .on_click(move |_| connected.set(!connected.get_untracked()))
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.action.is_some()),
                        move || {
                            action("connectors-add", "Add connector", move || {
                                if let Some(f) = latest.now(|p| p.action.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    )),
            )
            .child(windowed(
                78.0,
                420.0,
                rows,
                |r| r.id.clone(),
                move |r| {
                    let confirm = Signal::new(false);
                    let open = move || {
                        r.with(|r| {
                            r.status == ConnectorStatus::Connected && expanded.with(|v| v.as_ref() == Some(&r.id))
                        })
                    };
                    let tools = Computed::new(move || r.with(|r| r.tools.clone()));
                    col(5.0)
                        .child(heading(move || r.with(|r| r.name.clone())))
                        .child(
                            col(0.0)
                                .role(Role::Status)
                                .child(quiet(c, move || r.with(|r| r.status.label().into()))),
                        )
                        .child(quiet(c, move || {
                            r.with(|r| {
                                match r.status {
                                    ConnectorStatus::Connected => r.account.clone(),
                                    ConnectorStatus::Disabled => r.admin_note.clone(),
                                    ConnectorStatus::Error => r.error.clone(),
                                    _ => r.description.clone(),
                                }
                                .unwrap_or_default()
                            })
                        }))
                        .child(show(
                            move || {
                                r.with(|r| {
                                    matches!(
                                        r.status,
                                        ConnectorStatus::Available
                                            | ConnectorStatus::Connecting
                                            | ConnectorStatus::NeedsReauth
                                            | ConnectorStatus::Error
                                    )
                                })
                            },
                            move || {
                                button_label("connectors-connect", move || {
                                    r.with(|r| match r.status {
                                        ConnectorStatus::Connecting => "Connecting".into(),
                                        ConnectorStatus::NeedsReauth => format!("Reconnect {}", r.name),
                                        ConnectorStatus::Error => format!("Try {} again", r.name),
                                        _ => format!("Connect {}", r.name),
                                    })
                                })
                                .disabled(move || r.with(|r| r.status == ConnectorStatus::Connecting))
                                .on_click(move |_| {
                                    let (id, reconnect) =
                                        r.with_untracked(|r| (r.id.clone(), r.status == ConnectorStatus::NeedsReauth));
                                    if let Some(f) = latest.now(|p| {
                                        if reconnect {
                                            p.on_reconnect.clone()
                                        } else {
                                            p.on_connect.clone()
                                        }
                                    }) {
                                        f.call(id);
                                    }
                                })
                            },
                        ))
                        .child(show(
                            move || r.with(|r| r.status == ConnectorStatus::Connected),
                            move || {
                                row(6.0)
                                    .child(
                                        action("connectors-tools", "Tools", move || {
                                            let id = r.with_untracked(|r| r.id.clone());
                                            expanded.set(
                                                (!expanded.with_untracked(|v| v.as_ref() == Some(&id))).then_some(id),
                                            );
                                        })
                                        .aria_expanded(move || Some(open())),
                                    )
                                    .child(show(
                                        move || data.with(|p| p.on_disconnect.is_some()) && !confirm.get(),
                                        move || {
                                            action("connectors-disconnect", "Disconnect", move || confirm.set(true))
                                        },
                                    ))
                            },
                        ))
                        .child(show(
                            move || confirm.get() && r.with(|r| r.status == ConnectorStatus::Connected),
                            move || {
                                row(6.0)
                                    .on_key_down(move |e| {
                                        if e.key == gui::Key::Named(gui::NamedKey::Escape) {
                                            confirm.set(false);
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                    .child(action("connectors-cancel", "Cancel", move || confirm.set(false)))
                                    .child(action("connectors-confirm", "Confirm disconnect", move || {
                                        confirm.set(false);
                                        if let Some(f) = latest.now(|p| p.on_disconnect.clone()) {
                                            f.call(r.with_untracked(|r| r.id.clone()));
                                        }
                                    }))
                            },
                        ))
                        .child(show(open, move || {
                            col(5.0)
                                .child(show(
                                    move || {
                                        data.with(|p| {
                                            p.on_permission_change_all.is_some() || p.on_permission_change.is_some()
                                        })
                                    },
                                    move || {
                                        permission_group(c, ConnectorPermission::Ask, move |mode| {
                                            let (id, tools) = r.with_untracked(|r| (r.id.clone(), r.tools.clone()));
                                            if let Some(f) = latest.now(|p| p.on_permission_change_all.clone()) {
                                                f.call((id, mode));
                                            } else if let Some(f) = latest.now(|p| p.on_permission_change.clone()) {
                                                for tool in tools {
                                                    f.call((id.clone(), tool.id, mode));
                                                }
                                            }
                                        })
                                    },
                                ))
                                .child(windowed(
                                    54.0,
                                    230.0,
                                    tools,
                                    |t| t.id.clone(),
                                    move |t| {
                                        col(4.0).child(quiet(c, move || t.with(|t| t.label.clone()))).child(
                                            crate::observability::parts::segmented(
                                                c,
                                                "connectors-permission",
                                                "Tool permission",
                                                PERMISSIONS.to_vec(),
                                                move || t.with(|t| t.permission),
                                                move |permission| {
                                                    if let Some(f) = latest.now(|p| p.on_permission_change.clone()) {
                                                        f.call((
                                                            r.with_untracked(|r| r.id.clone()),
                                                            t.with_untracked(|t| t.id.clone()),
                                                            permission,
                                                        ));
                                                    }
                                                },
                                            ),
                                        )
                                    },
                                ))
                        }))
                },
            ))
    })
    .into_element()
}

const PERMISSIONS: [(&str, ConnectorPermission); 3] = [
    ("Allow", ConnectorPermission::Allow),
    ("Ask", ConnectorPermission::Ask),
    ("Deny", ConnectorPermission::Deny),
];

fn permission_group(
    c: crate::theme::ChatcnHandle,
    initial: ConnectorPermission,
    pick: impl Fn(ConnectorPermission) + Copy + 'static,
) -> Div {
    let value = Signal::new(initial);
    crate::observability::parts::segmented(
        c,
        "connectors-permission-all",
        "All tools",
        PERMISSIONS.to_vec(),
        move || value.get(),
        move |mode| {
            value.set(mode);
            pick(mode);
        },
    )
}

impl ConnectorStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Available => "Available",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::NeedsReauth => "Reconnect needed",
            Self::Error => "Couldn't connect",
            Self::Disabled => "Off",
        }
    }
}
