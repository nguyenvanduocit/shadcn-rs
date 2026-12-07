//! Api-keys.
use super::parts::{action, button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Signal, Toggled};
use std::time::SystemTime;
/// Where a key stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ApiKeyStatus {
    /// In use.
    #[default]
    Active,
    /// Expires soon.
    Expiring,
    /// Not used for a long time.
    Stale,
    /// Past its expiry.
    Expired,
    /// Revoked.
    Revoked,
}
/// One API key, as the list shows it (never its secret).
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeyRecord {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The last four characters of its secret.
    pub last_four: String,
    /// The ids of the scopes it grants.
    pub scopes: Vec<String>,
    /// When it was made.
    pub created_at: Option<SystemTime>,
    /// When it was last used.
    pub last_used_at: Option<SystemTime>,
    /// When it expires.
    pub expires_at: Option<SystemTime>,
    /// Where it stands.
    pub status: ApiKeyStatus,
}

impl ApiKeyRecord {
    setters!(id: String, name: String, last_four: String, scopes: Vec<String>, created_at: Option<SystemTime>, last_used_at: Option<SystemTime>, expires_at: Option<SystemTime>, status: ApiKeyStatus);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeyScope {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it grants.
    pub description: Option<String>,
}

impl ApiKeyScope {
    setters!(id: String, label: String, description: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeyExpiry {
    /// Days until a new key expires; none never expires.
    pub days: Option<u32>,
    /// Its words, in place of the day count.
    pub label: Option<String>,
}

impl ApiKeyExpiry {
    setters!(days: Option<u32>, label: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeyCreate {
    /// The new key's name.
    pub name: String,
    /// The ids of the scopes it grants.
    pub scopes: Vec<String>,
    /// Days until it expires; none never expires.
    pub expires_in_days: Option<u32>,
}

impl ApiKeyCreate {
    setters!(name: String, scopes: Vec<String>, expires_in_days: Option<u32>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct ApiKeyReveal {
    /// The key's id; a new id shows the secret once more.
    pub id: String,
    /// The key's name.
    pub name: String,
    /// The secret, shown once.
    pub secret: String,
}

impl ApiKeyReveal {
    setters!(id: String, name: String, secret: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeysLabels {
    /// The list's heading.
    pub title: String,
    /// What the list says with no keys.
    pub empty: String,
}
impl Default for ApiKeysLabels {
    fn default() -> Self {
        Self {
            title: "API keys".into(),
            empty: "No API keys".into(),
        }
    }
}
impl ApiKeysLabels {
    setters!(title: String, empty: String);
}
/// Options and live data for api-keys.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiKeysProps {
    /// The keys.
    pub keys: Vec<ApiKeyRecord>,
    /// The scopes a new key can grant.
    pub scopes: Vec<ApiKeyScope>,
    /// The expiries a new key can take.
    pub expiries: Vec<ApiKeyExpiry>,
    /// Hours a rotated key keeps working.
    pub grace_hours: u32,
    /// Days unused after which a key is stale.
    pub stale_days: u32,
    /// The environment variable the secret goes in (`OPENAI_API_KEY`).
    pub env_name: Option<String>,
    /// The time statuses are judged at; none reads the clock.
    pub now: Option<SystemTime>,
    /// Its words.
    pub labels: ApiKeysLabels,
    /// A secret to show once (after create or rotate).
    pub reveal: Option<ApiKeyReveal>,
    /// Called when the user has closed the revealed secret.
    pub on_reveal_done: Option<gui::Callback<()>>,
    /// Make a key.
    pub on_create: Option<gui::Callback<ApiKeyCreate>>,
    /// Called with the id of a key to rotate.
    pub on_rotate: Option<gui::Callback<String>>,
    /// Called with the id of a key to revoke.
    pub on_revoke: Option<gui::Callback<String>>,
}
impl Default for ApiKeysProps {
    fn default() -> Self {
        Self {
            keys: Default::default(),
            scopes: Default::default(),
            expiries: [Some(30), Some(90), Some(365), None]
                .into_iter()
                .map(|days| ApiKeyExpiry::default().days(days))
                .collect(),
            grace_hours: 24,
            stale_days: 90,
            env_name: Default::default(),
            now: Default::default(),
            labels: Default::default(),
            reveal: Default::default(),
            on_reveal_done: Default::default(),
            on_create: Default::default(),
            on_rotate: Default::default(),
            on_revoke: Default::default(),
        }
    }
}
impl ApiKeysProps {
    setters!(keys: Vec<ApiKeyRecord>, scopes: Vec<ApiKeyScope>, expiries: Vec<ApiKeyExpiry>, grace_hours: u32, stale_days: u32, env_name: Option<String>, now: Option<SystemTime>, labels: ApiKeysLabels, reveal: Option<ApiKeyReveal>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_reveal_done(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reveal_done = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_create(mut self, f: impl Fn(ApiKeyCreate) + 'static) -> Self {
        self.on_create = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_rotate(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_rotate = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_revoke(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_revoke = Some(gui::Callback::new(f));
        self
    }
}
/// Build the api-keys.
pub fn api_keys<M>(props: impl IntoValue<ApiKeysProps, M>) -> Element {
    let props: Value<ApiKeysProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let keys = Computed::new(move || data.with(|p| p.keys.clone()));
        let form = Signal::new(false);
        let name = Signal::new(String::new());
        let scopes = Signal::new(Vec::<String>::new());
        let selected_expiry = Signal::new(None::<ApiKeyExpiry>);
        let available_scopes = Computed::new(move || data.with(|p| p.scopes.clone()));
        let expiries = Computed::new(move || data.with(|p| p.expiries.clone()));
        let create_guard = crate::evals::scores_parts::OnePress::new(move || form.get());
        card("api-keys")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(show(
                move || keys.with(Vec::is_empty),
                move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(show(
                move || data.with(|p| p.on_create.is_some()) && !form.get(),
                move || {
                    action("api-keys-create", "New API key", move || {
                        name.set(String::new());
                        scopes.set(Vec::new());
                        selected_expiry.set(None);
                        form.set(true);
                    })
                },
            ))
            .child(show(
                move || form.get(),
                move || {
                    col(6.0)
                        .child(
                            shadcn::input()
                                .model(name)
                                .named("api-keys-name")
                                .placeholder("Key name"),
                        )
                        .child(windowed(
                            36.0,
                            170.0,
                            available_scopes,
                            |s| s.id.clone(),
                            move |s| {
                                button_label("api-keys-scope", move || s.with(|s| s.label.clone()))
                                    .aria_pressed(move || {
                                        Some(if s.with(|s| scopes.with(|v| v.contains(&s.id))) {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        })
                                    })
                                    .on_click(move |_| {
                                        let id = s.with_untracked(|s| s.id.clone());
                                        scopes.update(|v| {
                                            if v.contains(&id) {
                                                v.retain(|s| s != &id);
                                            } else {
                                                v.push(id);
                                            }
                                        });
                                    })
                            },
                        ))
                        .child(windowed(
                            34.0,
                            130.0,
                            expiries,
                            |e| format!("{:?}", e.days),
                            move |e| {
                                button_label("api-keys-expiry", move || e.with(ApiKeyExpiry::text))
                                    .aria_pressed(move || {
                                        Some(
                                            if selected_expiry
                                                .get()
                                                .as_ref()
                                                .is_some_and(|s| e.with(|e| e.days == s.days))
                                            {
                                                Toggled::True
                                            } else {
                                                Toggled::False
                                            },
                                        )
                                    })
                                    .on_click(move |_| selected_expiry.set(Some(e.get_untracked())))
                            },
                        ))
                        .child(
                            row(6.0)
                                .child(action("api-keys-cancel", "Cancel", move || form.set(false)))
                                .child(
                                    action("api-keys-submit", "Create key", move || {
                                        let name = name.get_untracked().trim().to_owned();
                                        let expiry = selected_expiry
                                            .get_untracked()
                                            .or_else(|| expiries.with_untracked(|e| e.first().cloned()));
                                        if !name.is_empty()
                                            && let Some(expiry) = expiry
                                            && expiries.with_untracked(|e| e.contains(&expiry))
                                            && let Some(f) = latest.now(|p| p.on_create.clone())
                                        {
                                            let selected = scopes
                                                .get_untracked()
                                                .into_iter()
                                                .filter(|id| {
                                                    available_scopes.with_untracked(|v| v.iter().any(|s| s.id == *id))
                                                })
                                                .collect();
                                            create_guard.run(|| {
                                                f.call(
                                                    ApiKeyCreate::default()
                                                        .name(name)
                                                        .scopes(selected)
                                                        .expires_in_days(expiry.days),
                                                );
                                                form.set(false);
                                            });
                                        }
                                    })
                                    .disabled(move || {
                                        name.with(|v| v.trim().is_empty()) || expiries.with(Vec::is_empty)
                                    }),
                                ),
                        )
                },
            ))
            .child(windowed(
                71.0,
                360.0,
                keys,
                |k| k.id.clone(),
                move |k| {
                    let confirm = Signal::new(None::<bool>);
                    let guard = crate::evals::scores_parts::OnePress::new(move || k.get());
                    col(5.0)
                        .child(heading(move || k.with(|k| k.name.clone())))
                        .child(quiet(c, move || {
                            k.with(|k| format!("•••• {} · {:?}", k.last_four, k.status))
                        }))
                        .child(quiet(c, move || k.with(|k| k.scopes.join(", "))))
                        .child(show(
                            move || confirm.with(Option::is_none) && k.with(|k| k.status != ApiKeyStatus::Revoked),
                            move || {
                                row(6.0)
                                    .child(show(
                                        move || data.with(|p| p.on_rotate.is_some()),
                                        move || action("api-keys-rotate", "Rotate", move || confirm.set(Some(true))),
                                    ))
                                    .child(show(
                                        move || data.with(|p| p.on_revoke.is_some()),
                                        move || action("api-keys-revoke", "Revoke", move || confirm.set(Some(false))),
                                    ))
                            },
                        ))
                        .child(show(
                            move || confirm.with(Option::is_some),
                            move || {
                                row(6.0)
                                    .child(quiet(c, move || {
                                        if confirm.get() == Some(true) {
                                            data.with(|p| {
                                                format!("The old key works for {} hours after rotation.", p.grace_hours)
                                            })
                                        } else {
                                            "Revoking stops this key immediately.".into()
                                        }
                                    }))
                                    .child(action("api-keys-abort", "Cancel", move || confirm.set(None)))
                                    .child(action("api-keys-confirm", "Confirm", move || {
                                        if let Some(rotate) = confirm.get_untracked() {
                                            confirm.set(None);
                                            if let Some(f) = latest.now(|p| {
                                                if rotate {
                                                    p.on_rotate.clone()
                                                } else {
                                                    p.on_revoke.clone()
                                                }
                                            }) {
                                                guard.run(|| {
                                                    f.call(k.with_untracked(|k| k.id.clone()));
                                                });
                                            }
                                        }
                                    }))
                            },
                        ))
                },
            ))
            .child(dynamic_view(
                move || data.with(|p| p.reveal.as_ref().map(|r| r.id.clone())),
                move |id| {
                    id.as_ref().map(|_| {
                        super::key_reveal_once::key_reveal_once(move || {
                            let (r, env) = data.with(|p| (p.reveal.clone().unwrap_or_default(), p.env_name.clone()));
                            super::key_reveal_once::KeyRevealOnceProps::default()
                                .secret(r.secret)
                                .name(r.name)
                                .env_name(env)
                                .on_done(move || {
                                    if let Some(f) = latest.now(|p| p.on_reveal_done.clone()) {
                                        f.call(());
                                    }
                                })
                        })
                    })
                },
            ))
    })
    .into_element()
}

impl std::fmt::Debug for ApiKeyReveal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiKeyReveal")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}
impl ApiKeyExpiry {
    fn text(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| self.days.map(|n| format!("{n} days")).unwrap_or_else(|| "Never".into()))
    }
}
