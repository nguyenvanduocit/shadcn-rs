//! Seat-manager.
use super::parts::{action, button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal, Toggled};
use std::time::SystemTime;
/// Where a member's seat stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SeatStatus {
    /// A member.
    #[default]
    Active,
    /// Invited, not yet joined.
    Invited,
    /// Suspended by an admin.
    Suspended,
}
/// One member of the workspace.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SeatMember {
    /// Their stable id.
    pub id: String,
    /// Their email address.
    pub email: String,
    /// Their name.
    pub name: Option<String>,
    /// The id of their role.
    pub role: String,
    /// Where their seat stands.
    pub status: SeatStatus,
    /// When they were last active.
    pub last_active_at: Option<SystemTime>,
    /// Whether this is the signed-in user.
    pub you: bool,
    /// Whether they own the workspace.
    pub owner: bool,
}

impl SeatMember {
    setters!(id: String, email: String, name: Option<String>, role: String, status: SeatStatus, last_active_at: Option<SystemTime>, you: bool, owner: bool);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SeatRole {
    /// Its stable id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it may do.
    pub description: Option<String>,
}

impl SeatRole {
    setters!(id: String, label: String, description: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SeatManagerLabels {
    /// The heading.
    pub title: String,
}
impl Default for SeatManagerLabels {
    fn default() -> Self {
        Self {
            title: "Seat manager".into(),
        }
    }
}
impl SeatManagerLabels {
    setters!(title: String);
}
/// Options and live data for seat-manager.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SeatManagerProps {
    /// The members.
    pub members: Vec<SeatMember>,
    /// The roles a member can have.
    pub roles: Vec<SeatRole>,
    /// How many seats are bought.
    pub seats: usize,
    /// What a seat costs, as written.
    pub seat_price: String,
    /// The time activity is judged at; none reads the clock.
    pub now: Option<SystemTime>,
    /// The locale times are written in.
    pub locale: String,
    /// Its words.
    pub labels: SeatManagerLabels,
    /// Called with the emails to invite and the role id they get.
    pub on_invite: Option<gui::Callback<(Vec<String>, String)>>,
    /// Called with a member's id and their new role id.
    pub on_role_change: Option<gui::Callback<(String, String)>>,
    /// Called with the id of a member to remove.
    pub on_remove: Option<gui::Callback<String>>,
    /// Called with the id of an invited member to invite again.
    pub on_resend: Option<gui::Callback<String>>,
    /// Buy more seats.
    pub on_add_seats: Option<gui::Callback<()>>,
}

impl SeatManagerProps {
    setters!(members: Vec<SeatMember>, roles: Vec<SeatRole>, seats: usize, seat_price: String, now: Option<SystemTime>, locale: String, labels: SeatManagerLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_invite(mut self, f: impl Fn((Vec<String>, String)) + 'static) -> Self {
        self.on_invite = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_role_change(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.on_role_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_resend(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_resend = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_add_seats(mut self, f: impl Fn() + 'static) -> Self {
        self.on_add_seats = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the seat-manager.
pub fn seat_manager<M>(props: impl IntoValue<SeatManagerProps, M>) -> Element {
    let props: Value<SeatManagerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let members = Computed::new(move || data.with(|p| p.members.clone()));
        let raw = Signal::new(String::new());
        let role = Signal::new(String::new());
        let invites = Computed::new(move || {
            data.with(|p| {
                let mut emails = Vec::new();
                let mut invalid = Vec::new();
                for email in raw
                    .get()
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|e| !e.is_empty())
                {
                    let email = email.to_lowercase();
                    if !email.split_once('@').is_some_and(|(user, domain)| {
                        !user.is_empty()
                            && !domain.contains('@')
                            && domain.contains('.')
                            && domain.split('.').all(|s| !s.is_empty())
                    }) {
                        invalid.push(email);
                    } else if !emails.contains(&email)
                        && !p.members.iter().any(|m| m.email.eq_ignore_ascii_case(&email))
                    {
                        emails.push(email);
                    }
                }
                (emails, invalid)
            })
        });
        let roles = Computed::new(move || data.with(|p| p.roles.clone()));
        let guard = crate::evals::scores_parts::OnePress::new(move || raw.get());
        card("seat-manager")
            .child(heading(move || {
                data.with(|p| format!("{} · {} / {} seats", p.labels.title, p.members.len(), p.seats))
            }))
            .child(show(
                move || data.with(|p| p.on_add_seats.is_some()),
                move || {
                    action("seat-manager-add", "Add seats", move || {
                        if let Some(f) = latest.now(|p| p.on_add_seats.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
            .child(show(
                move || data.with(|p| p.on_invite.is_some()),
                move || {
                    col(6.0)
                        .child(
                            shadcn::input()
                                .model(raw)
                                .placeholder("Email addresses")
                                .named("seat-manager-invite-field"),
                        )
                        .child(windowed(
                            32.0,
                            108.0,
                            roles,
                            |r| r.id.clone(),
                            move |r| {
                                button_label("seat-manager-invite-role", move || r.with(|v| v.label.clone()))
                                    .aria_pressed(move || {
                                        Some(if r.with(|r| r.id == role.get()) {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        })
                                    })
                                    .on_click(move |_| role.set(r.with_untracked(|r| r.id.clone())))
                            },
                        ))
                        .child(col(0.0).role(Role::Status).child(quiet(c, move || {
                            invites.with(|(valid, invalid)| {
                                data.with(|p| {
                                    let additional =
                                        p.members.len().saturating_add(valid.len()).saturating_sub(p.seats);
                                    if !invalid.is_empty() {
                                        format!("Check {}", invalid.join(", "))
                                    } else if additional > 0 {
                                        format!("{additional} extra seats · {} each", p.seat_price)
                                    } else {
                                        format!("{} invites ready", valid.len())
                                    }
                                })
                            })
                        })))
                        .child(
                            action("seat-manager-invite", "Send invites", move || {
                                let (valid, invalid) = invites.get_untracked();
                                let id = role.get_untracked();
                                let selected = roles.with_untracked(|r| {
                                    r.iter()
                                        .find(|r| r.id == id)
                                        .or_else(|| r.first())
                                        .map(|r| r.id.clone())
                                });
                                if !valid.is_empty()
                                    && invalid.is_empty()
                                    && let Some(id) = selected
                                    && let Some(f) = latest.now(|p| p.on_invite.clone())
                                {
                                    guard.run(|| {
                                        f.call((valid, id));
                                    });
                                }
                            })
                            .disabled(move || {
                                invites.with(|(a, b)| a.is_empty() || !b.is_empty()) || roles.with(Vec::is_empty)
                            }),
                        )
                },
            ))
            .child(windowed(
                68.0,
                360.0,
                members,
                |m| m.id.clone(),
                move |m| {
                    let confirm = Signal::new(false);
                    let edit = Signal::new(false);
                    let allowed = move || m.with(|m| !m.owner && !m.you);
                    col(6.0)
                        .child(heading(move || {
                            m.with(|m| m.name.clone().unwrap_or_else(|| m.email.clone()))
                        }))
                        .child(quiet(c, move || {
                            m.with(|m| format!("{} · {} · {:?}", m.email, m.role, m.status))
                        }))
                        .child(show(
                            move || allowed() && data.with(|p| p.on_role_change.is_some()),
                            move || {
                                col(4.0)
                                    .child(action("seat-manager-edit-role", "Change role", move || {
                                        edit.set(!edit.get_untracked())
                                    }))
                                    .child(show(
                                        move || edit.get(),
                                        move || {
                                            windowed(
                                                30.0,
                                                130.0,
                                                roles,
                                                |r| r.id.clone(),
                                                move |r| {
                                                    button_label("seat-manager-role", move || {
                                                        r.with(|r| r.label.clone())
                                                    })
                                                    .on_click(
                                                        move |_| {
                                                            edit.set(false);
                                                            if let Some(f) = latest.now(|p| p.on_role_change.clone()) {
                                                                f.call((
                                                                    m.with_untracked(|m| m.id.clone()),
                                                                    r.with_untracked(|r| r.id.clone()),
                                                                ));
                                                            }
                                                        },
                                                    )
                                                },
                                            )
                                        },
                                    ))
                            },
                        ))
                        .child(show(
                            move || m.with(|m| m.status == SeatStatus::Invited) && data.with(|p| p.on_resend.is_some()),
                            move || {
                                action("seat-manager-resend", "Resend invite", move || {
                                    if let Some(f) = latest.now(|p| p.on_resend.clone()) {
                                        f.call(m.with_untracked(|m| m.id.clone()));
                                    }
                                })
                            },
                        ))
                        .child(show(
                            move || allowed() && data.with(|p| p.on_remove.is_some()),
                            move || {
                                col(5.0)
                                    .child(show(
                                        move || !confirm.get(),
                                        move || action("seat-manager-remove", "Remove", move || confirm.set(true)),
                                    ))
                                    .child(show(
                                        move || confirm.get(),
                                        move || {
                                            row(5.0)
                                                .on_key_down(move |e| {
                                                    if e.key == gui::Key::Named(gui::NamedKey::Escape) {
                                                        confirm.set(false);
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                                .child(action("seat-manager-cancel-remove", "Cancel", move || {
                                                    confirm.set(false)
                                                }))
                                                .child(action(
                                                    "seat-manager-confirm-remove",
                                                    "Remove member",
                                                    move || {
                                                        confirm.set(false);
                                                        if let Some(f) = latest.now(|p| p.on_remove.clone()) {
                                                            f.call(m.with_untracked(|m| m.id.clone()));
                                                        }
                                                    },
                                                ))
                                        },
                                    ))
                            },
                        ))
                },
            ))
    })
    .into_element()
}
