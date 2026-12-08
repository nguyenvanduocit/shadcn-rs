//! Review exactly which permissions the host will grant before connecting.
use super::b31_parts::{list, unit_action};
use super::widget_skeletons::{action, card, column, heading, line, row, status};
use crate::evals::scores_parts::OnePress;
use gui::prelude::*;
use gui::{Computed, Element};

/// Identity of the endpoint requesting access.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuthService {
    /// Display name.
    pub name: String,
    /// Host supplied by the authorization provider.
    pub host: String,
    /// Publisher name.
    pub publisher: String,
    /// Trust statement verified by the host.
    pub verified: bool,
    /// Optional text mark.
    pub mark: String,
}
/// One permission, using an ID the provider recognizes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuthScope {
    /// Provider scope ID.
    pub id: String,
    /// Permission name.
    pub label: String,
    /// Full permission explanation.
    pub detail: String,
    /// Whether this permits changing remote data.
    pub write: bool,
    /// Whether the connection requires the permission.
    pub required: bool,
}
/// Where the authorization is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OAuthConnectStatus {
    /// Metadata is arriving.
    Loading,
    /// Review the request.
    #[default]
    Idle,
    /// Browser authorization is in progress.
    Authorizing,
    /// The credential is connected.
    Connected,
    /// Authorization failed.
    Error,
    /// A new grant is needed.
    Expired,
}
/// Identity, permission choices and authorization actions.
#[derive(Clone)]
#[non_exhaustive]
pub struct OAuthConnectProps {
    /// Service.
    pub service: gui::value::Value<OAuthService>,
    /// Reason.
    pub reason: String,
    /// Scopes.
    pub scopes: gui::value::Value<Vec<OAuthScope>>,
    /// Value.
    pub value: Option<gui::Bind<Vec<String>>>,
    /// Status.
    pub status: gui::value::Value<OAuthConnectStatus>,
    /// On connect.
    pub on_connect: Option<gui::Callback<Vec<String>>>,
    /// On decline.
    pub on_decline: Option<gui::Callback<()>>,
    /// On reopen.
    pub on_reopen: Option<gui::Callback<()>>,
    /// On cancel.
    pub on_cancel: Option<gui::Callback<()>>,
    /// On disconnect.
    pub on_disconnect: Option<gui::Callback<()>>,
    /// Account.
    pub account: gui::value::Value<String>,
    /// Error.
    pub error: gui::value::Value<String>,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// Connect label.
    pub connect_label: String,
    /// Decline label.
    pub decline_label: String,
    /// Required label.
    pub required_label: String,
    /// Write label.
    pub write_label: String,
    /// Expired label.
    pub expired_label: String,
}
impl Default for OAuthConnectProps {
    fn default() -> Self {
        Self {
            service: gui::value::Value::Fixed(OAuthService::default()),
            reason: "".to_owned(),
            scopes: gui::value::Value::Fixed(Vec::new()),
            value: Default::default(),
            status: gui::value::Value::Fixed(OAuthConnectStatus::Idle),
            on_connect: None,
            on_decline: None,
            on_reopen: None,
            on_cancel: None,
            on_disconnect: None,
            account: gui::value::Value::Fixed(String::new()),
            error: gui::value::Value::Fixed(String::new()),
            disabled: gui::value::Value::Fixed(false),
            connect_label: "Connect".to_owned(),
            decline_label: "Not now".to_owned(),
            required_label: "Required".to_owned(),
            write_label: "Can make changes".to_owned(),
            expired_label: "Connection expired".to_owned(),
        }
    }
}
impl OAuthConnectProps {
    setters!(reason: String, value: Option<gui::Bind<Vec<String>>>, connect_label: String, decline_label: String, required_label: String, write_label: String, expired_label: String);
    /// Set the service.
    pub fn service<M>(mut self, v: impl gui::value::IntoValue<OAuthService, M>) -> Self {
        self.service = v.into_value();
        self
    }
    /// Set the scopes.
    pub fn scopes<M>(mut self, v: impl gui::value::IntoValue<Vec<OAuthScope>, M>) -> Self {
        self.scopes = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<OAuthConnectStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the on connect callback.
    pub fn on_connect(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_connect = Some(gui::Callback::new(f));
        self
    }
    /// Set the on decline callback.
    pub fn on_decline(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_decline = Some(gui::Callback::new(f));
        self
    }
    /// Set the on reopen callback.
    pub fn on_reopen(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_reopen = Some(gui::Callback::new(f));
        self
    }
    /// Set the on cancel callback.
    pub fn on_cancel(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_cancel = Some(gui::Callback::new(f));
        self
    }
    /// Set the on disconnect callback.
    pub fn on_disconnect(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_disconnect = Some(gui::Callback::new(f));
        self
    }
    /// Set the account.
    pub fn account<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.account = v.into_value();
        self
    }
    /// Set the error.
    pub fn error<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.error = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

/// Show the permission review and host-controlled authorization state.
pub fn oauth_connect(props: OAuthConnectProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let external = p.value.is_some();
        let selections = gui::use_model(p.value.unwrap_or_default());
        let scopes = Computed::new(move || crate::read(&p.scopes));
        if !external {
            let _scopes = gui::watch(
                move || scopes.get(),
                move |now, before| {
                    selections.update(|selected| {
                        selected.retain(|id| now.iter().any(|scope| &scope.id == id));
                        selected.extend(
                            now.iter()
                                .filter(|scope| !before.iter().any(|old| old.id == scope.id))
                                .map(|scope| scope.id.clone()),
                        );
                    });
                },
            );
            gui::on_mounted(move || {
                selections.set(scopes.with(|scopes| scopes.iter().map(|scope| scope.id.clone()).collect()))
            });
        }
        let service = Computed::new(move || crate::read(&p.service));
        let stage = Computed::new(move || crate::read(&p.status));
        let disabled = Computed::new(move || crate::read(&p.disabled));
        let can_review = move || {
            !disabled.get()
                && matches!(
                    stage.get(),
                    OAuthConnectStatus::Idle | OAuthConnectStatus::Error | OAuthConnectStatus::Expired
                )
        };
        let granted = move || {
            scopes.with(|scopes| {
                let selected = selections.get().unwrap_or_default();
                scopes
                    .iter()
                    .filter(|scope| scope.required || selected.contains(&scope.id))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        };
        let summary = move || {
            let granted = granted();
            let (granted_names, excluded) = scopes.with(|scopes| {
                (
                    granted
                        .iter()
                        .map(|scope| scope.label.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    scopes
                        .iter()
                        .filter(|scope| !granted.iter().any(|selected| selected.id == scope.id))
                        .map(|scope| scope.label.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            });
            format!(
                "Grant: {}. Withhold: {}.",
                if granted_names.is_empty() {
                    "none"
                } else {
                    &granted_names
                },
                if excluded.is_empty() { "none" } else { &excluded }
            )
        };
        let required = p.required_label;
        let write = p.write_label;
        let permissions = list(
            scopes,
            |scope| scope.id.clone(),
            48.0,
            260.0,
            move |scope| {
                let required = required.clone();
                let write = write.clone();
                row()
                    .align_items(Align::Center)
                    .child(
                        shadcn::checkbox()
                            .checked(move || {
                                shadcn::CheckedState::from(scope.with(|scope| {
                                    scope.as_ref().is_some_and(|scope| {
                                        scope.required
                                            || selections.with(|ids| ids.contains(&scope.id)).unwrap_or(false)
                                    })
                                }))
                            })
                            .disabled(move || {
                                !can_review() || scope.with(|scope| scope.as_ref().is_none_or(|scope| scope.required))
                            })
                            .class(move |node| {
                                node.named("oauth-scope")
                                    .aria_label(move || scope.with(|s| s.as_ref().map(|s| s.label.clone())))
                                    .aria_description(move || {
                                        scope.with(|s| s.as_ref().map_or_else(String::new, |s| s.detail.clone()))
                                    })
                            })
                            .on_change(move |checked| {
                                if can_review()
                                    && let Some(scope) = scope.get_untracked().filter(|scope| !scope.required)
                                {
                                    selections.update(|ids| {
                                        ids.retain(|id| id != &scope.id);
                                        if checked {
                                            ids.push(scope.id);
                                        }
                                    });
                                }
                            }),
                    )
                    .child(
                        column()
                            .child(line(move || {
                                scope.with(|scope| {
                                    scope.as_ref().map_or_else(String::new, |scope| {
                                        format!(
                                            "{}{}{}",
                                            scope.label,
                                            if scope.required {
                                                format!(" · {required}")
                                            } else {
                                                String::new()
                                            },
                                            if scope.write {
                                                format!(" · {write}")
                                            } else {
                                                String::new()
                                            }
                                        )
                                    })
                                })
                            }))
                            .child(line(move || {
                                scope.with(|s| s.as_ref().map_or_else(String::new, |s| s.detail.clone()))
                            })),
                    )
            },
        );
        let connect = p.on_connect;
        let re = p.on_reopen;
        let accept = OnePress::new(move || (stage.get(), service.get()));
        let connect_label = p.connect_label;
        let connect_button = action(
            "oauth-connect-confirm",
            move || format!("{connect_label} · {} permissions", granted().len()),
            move || {
                if can_review()
                    && let Some(connect) = &connect
                    && accept.take()
                {
                    connect.call(granted().into_iter().map(|scope| scope.id).collect());
                }
            },
        )
        .disabled(move || !can_review() || accept.held());
        let mut review = column()
            .display(move || {
                if matches!(
                    stage.get(),
                    OAuthConnectStatus::Idle | OAuthConnectStatus::Error | OAuthConnectStatus::Expired
                ) {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .child(
                column()
                    .role(gui::Role::Group)
                    .aria_label("Requested permissions")
                    .aria_description(summary)
                    .child(permissions)
                    .child(status("oauth-summary", move || Some(summary()))),
            )
            .child(connect_button);
        if let Some(decline) = p.on_decline {
            review = review.child(
                action(
                    "oauth-decline",
                    move || p.decline_label.clone(),
                    move || {
                        decline.call(());
                    },
                )
                .disabled(move || !can_review()),
            );
        }
        let waiting = gui::component::show(
            move || stage.get() == OAuthConnectStatus::Authorizing,
            move || {
                let mut body = column()
                    .role(gui::Role::Status)
                    .child(line(|| "Waiting for authorization…".to_owned()));
                if re.is_some() {
                    body = body.child(unit_action("oauth-reopen", "Reopen authorization", re.clone()));
                }
                if p.on_cancel.is_some() {
                    body = body.child(unit_action("oauth-cancel", "Cancel", p.on_cancel.clone()));
                }
                body
            },
        );
        let account = Computed::new(move || crate::read(&p.account));
        let error = Computed::new(move || crate::read(&p.error));
        card("oauth-connect")
            .aria_busy(move || {
                matches!(
                    stage.get(),
                    OAuthConnectStatus::Loading | OAuthConnectStatus::Authorizing
                )
            })
            .child(heading(move || {
                service.with(|service| {
                    format!("{} Connect to {}", service.mark, service.name)
                        .trim()
                        .to_owned()
                })
            }))
            .child(line(move || {
                service.with(|service| {
                    format!(
                        "{} · {} · {}",
                        service.host,
                        service.publisher,
                        if service.verified {
                            "Verified publisher"
                        } else {
                            "Unverified publisher"
                        }
                    )
                })
            }))
            .child(gui::text(p.reason))
            .child(review)
            .child(waiting)
            .child(gui::component::show(
                move || stage.get() == OAuthConnectStatus::Connected,
                move || {
                    let mut result = column()
                        .role(gui::Role::Status)
                        .child(line(move || format!("Connected · {}", account.get())));
                    if p.on_disconnect.is_some() {
                        result = result.child(
                            unit_action("oauth-disconnect", "Disconnect", p.on_disconnect.clone())
                                .disabled(move || disabled.get()),
                        );
                    }
                    result
                },
            ))
            .child(status("oauth-status", move || match stage.get() {
                OAuthConnectStatus::Loading => Some("Loading authorization…".to_owned()),
                OAuthConnectStatus::Expired => Some("Connection expired".to_owned()),
                OAuthConnectStatus::Error => Some(error.get()),
                _ => None,
            }))
    })
    .into_element()
}
