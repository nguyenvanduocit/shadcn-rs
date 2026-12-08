//! Rsvp card for an app response.

use super::availability_picker::time_label;
use super::widget_skeletons::{action, card, column, heading, line, move_index, row, toggle};
use crate::agents::parts::Latest;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use gui::{Div, Role, div};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RsvpCardGuests {
    /// going value.
    pub going: u64,
    /// maybe value.
    pub maybe: u64,
    /// declined value.
    pub declined: u64,
    /// waiting value.
    pub waiting: u64,
}
impl RsvpCardGuests {
    setters!(going: u64, maybe: u64, declined: u64, waiting: u64);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RsvpCardEvent {
    /// id value.
    pub id: String,
    /// title value.
    pub title: String,
    /// start value.
    pub start: i64,
    /// end value.
    pub end: i64,
}
impl RsvpCardEvent {
    setters!(id: String, title: String, start: i64, end: i64);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RsvpCardSlot {
    /// start value.
    pub start: i64,
    /// end value.
    pub end: i64,
}
impl RsvpCardSlot {
    setters!(start: i64, end: i64);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RsvpCardProps {
    /// title setting.
    pub title: String,
    /// start setting.
    pub start: i64,
    /// end setting.
    pub end: i64,
    /// location setting.
    pub location: Option<String>,
    /// organizer setting.
    pub organizer: Option<String>,
    /// guests setting.
    pub guests: RsvpCardGuests,
    /// calendar setting.
    pub calendar: Vec<RsvpCardEvent>,
    /// suggestions setting.
    pub suggestions: Option<Vec<RsvpCardSlot>>,
    /// working hours setting.
    pub working_hours: (u8, u8),
    /// reply setting.
    pub reply: Option<Option<RsvpCardReply>>,
    /// default reply setting.
    pub default_reply: Option<RsvpCardReply>,
    /// on reply setting.
    pub on_reply: Option<Callback<RsvpCardReply, ()>>,
    /// on propose setting.
    pub on_propose: Option<Callback<RsvpCardSlot, ()>>,
    /// proposal setting.
    pub proposal: Option<RsvpCardSlot>,
    /// on withdraw setting.
    pub on_withdraw: Option<Callback<(), ()>>,
    /// status setting.
    pub status: RsvpCardStatus,
    /// time zone setting.
    pub time_zone: crate::composer::ScheduleZone,
    /// locale setting.
    pub locale: String,
    /// hour12 setting.
    pub hour12: bool,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// disabled setting.
    pub disabled: bool,
    /// propose label setting.
    pub propose_label: String,
}
impl Default for RsvpCardProps {
    fn default() -> Self {
        Self {
            title: "Invitation".to_owned(),
            start: Default::default(),
            end: Default::default(),
            location: Default::default(),
            organizer: Default::default(),
            guests: Default::default(),
            calendar: Default::default(),
            suggestions: Default::default(),
            working_hours: (9, 18),
            reply: Default::default(),
            default_reply: Default::default(),
            on_reply: None,
            on_propose: None,
            proposal: Default::default(),
            on_withdraw: None,
            status: Default::default(),
            time_zone: Default::default(),
            locale: "en-GB".to_owned(),
            hour12: Default::default(),
            on_retry: None,
            disabled: Default::default(),
            propose_label: "Propose time".to_owned(),
        }
    }
}
impl RsvpCardProps {
    setters!(title: String, start: i64, end: i64, location: Option<String>, organizer: Option<String>, guests: RsvpCardGuests, calendar: Vec<RsvpCardEvent>, suggestions: Option<Vec<RsvpCardSlot>>, working_hours: (u8, u8), reply: Option<Option<RsvpCardReply>>, default_reply: Option<RsvpCardReply>, proposal: Option<RsvpCardSlot>, status: RsvpCardStatus, time_zone: crate::composer::ScheduleZone, locale: String, hour12: bool, disabled: bool, propose_label: String);
    /// Install the on reply handler.
    #[must_use]
    pub fn on_reply(mut self, f: impl Fn(RsvpCardReply) + 'static) -> Self {
        self.on_reply = Some(Callback::new(f));
        self
    }
    /// Install the on propose handler.
    #[must_use]
    pub fn on_propose(mut self, f: impl Fn(RsvpCardSlot) + 'static) -> Self {
        self.on_propose = Some(Callback::new(f));
        self
    }
    /// Install the on withdraw handler.
    #[must_use]
    pub fn on_withdraw(mut self, f: impl Fn() + 'static) -> Self {
        self.on_withdraw = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// RSVP answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RsvpCardReply {
    /// Accept.
    Going,
    /// Tentative.
    Maybe,
    /// Reject.
    Declined,
}
/// State of the invitation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RsvpCardStatus {
    /// Can reply.
    #[default]
    Ready,
    /// Fetching.
    Loading,
    /// Fetch failed.
    Error,
    /// Organizer cancelled the event.
    Cancelled,
}

fn overlap(a: i64, b: i64, c: i64, d: i64) -> bool {
    a < b && c < d && a < d && c < b
}

fn calendar_ruler(p: Computed<RsvpCardProps>) -> Div {
    let c = crate::use_chatcn();
    let range = move || p.with(|p| (p.start.saturating_sub(3600), p.end.max(p.start).saturating_add(3600)));
    let position = move |time: i64| {
        let (from, to) = range();
        let length = to.saturating_sub(from).max(1);
        let delta = time.clamp(from, to).saturating_sub(from);
        let length = f64::from(u32::try_from(length).unwrap_or(u32::MAX));
        let delta = f64::from(u32::try_from(delta).unwrap_or(u32::MAX));
        crate::generative_ui::parts::narrow(100.0 * delta / length)
    };
    let calendar = move || {
        p.with(|p| {
            let (from, to) = range();
            p.calendar
                .iter()
                .filter(|e| overlap(e.start, e.end, from, to))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    column()
        .child(
            row()
                .child(line(move || {
                    p.with(|p| time_label(p.time_zone.local_seconds(range().0), p.hour12))
                }))
                .child(line(move || {
                    p.with(|p| time_label(p.time_zone.local_seconds(range().1), p.hour12))
                })),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(29.0)
                .background(move || c.get().inset)
                .child(each(
                    calendar,
                    |ev| ev.id.clone(),
                    move |item| {
                        let size = item;
                        let label = item;
                        div()
                            .position(Position::Absolute)
                            .left(move || pct(position(item.with_item(|ev| ev.start))))
                            .width(move || pct(size.with_item(|ev| (position(ev.end) - position(ev.start)).max(1.0))))
                            .height(26.0)
                            .overflow(Overflow::Hidden)
                            .role(Role::Group)
                            .aria_label(move || label.with_item(|ev| ev.title.clone()))
                            .background(move || c.get().fill_active)
                            .child(line(move || label.with_item(|ev| ev.title.clone())).truncate(true))
                    },
                )),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(29.0)
                .background(move || c.get().inset)
                .child(
                    div()
                        .position(Position::Absolute)
                        .height(26.0)
                        .overflow(Overflow::Hidden)
                        .left(move || pct(p.with(|p| position(p.start))))
                        .width(move || pct(p.with(|p| (position(p.end) - position(p.start)).max(1.0))))
                        .background(move || {
                            if p.with(|p| p.calendar.iter().any(|e| overlap(p.start, p.end, e.start, e.end))) {
                                c.get().status.amber.bg
                            } else {
                                c.get().status.green.bg
                            }
                        })
                        .child(line(move || p.with(|p| p.title.clone())).truncate(true)),
                ),
        )
}

/// Build the rsvp card.
pub fn rsvp_card<M>(props: impl IntoValue<RsvpCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let reply = Signal::new(gui::untrack(|| p.with(|p| p.default_reply)));
        let panel = Signal::new(false);
        let selection = Signal::new(None::<i64>);
        let chosen = move || p.with(|p| p.reply.unwrap_or_else(|| reply.get()));
        let state = move || p.with(|p| !p.disabled && p.status == RsvpCardStatus::Ready);
        let date = move |start, end| {
            p.with(|p| {
                let a = p.time_zone.local_seconds(start);
                let b = p.time_zone.local_seconds(end);
                let date = crate::observability::parts::civil_date(a.div_euclid(86400)).unwrap_or_default();
                format!(
                    "{date} · {}–{} · {}",
                    time_label(a, p.hour12),
                    time_label(b, p.hour12),
                    p.time_zone.name
                )
            })
        };
        let reply_press = crate::evals::scores_parts::OnePress::new(move || (chosen(), p.with(|p| p.status)));
        let send = crate::evals::scores_parts::OnePress::new(move || p.with(|p| (p.proposal.clone(), p.status)));
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(60), move || panel.get());
        let slots = Computed::new(move || {
            p.with(|p| {
                let _ = tick.get();
                if let Some(slots) = &p.suggestions {
                    return slots.clone();
                }
                let Some(duration) = p.end.checked_sub(p.start).filter(|d| *d > 0) else {
                    return vec![];
                };
                let local_day = p
                    .time_zone
                    .local_seconds(p.start)
                    .div_euclid(86400)
                    .saturating_mul(86400);
                let start = p
                    .time_zone
                    .instant(local_day.saturating_add(i64::from(p.working_hours.0.min(24)).saturating_mul(3600)));
                let end = p
                    .time_zone
                    .instant(local_day.saturating_add(i64::from(p.working_hours.1.min(24)).saturating_mul(3600)));
                let mut out = Vec::new();
                let mut cursor = start.max(
                    gui::clock::wall_time()
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .and_then(|t| i64::try_from(t.as_secs()).ok())
                        .unwrap_or(i64::MIN),
                );
                cursor = cursor.saturating_add(1800_i64.saturating_sub(cursor.rem_euclid(1800)) % 1800);
                while let Some(finish) = cursor.checked_add(duration).filter(|t| *t <= end) {
                    if cursor != p.start && p.calendar.iter().all(|ev| !overlap(cursor, finish, ev.start, ev.end)) {
                        out.push(RsvpCardSlot {
                            start: cursor,
                            end: finish,
                        });
                    }
                    let Some(next) = cursor.checked_add(1800) else {
                        break;
                    };
                    cursor = next;
                }
                out
            })
        });
        let picked = move || {
            slots.with(|s| {
                selection
                    .get()
                    .and_then(|t| s.iter().find(|slot| slot.start == t))
                    .or_else(|| s.first())
                    .cloned()
            })
        };
        card("rsvp-card")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| date(p.start, p.end))))
            .child(line(move || {
                p.with(|p| {
                    [p.organizer.clone(), p.location.clone()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
            }))
            .child(line(move || {
                p.with(|p| {
                    format!(
                        "{} going · {} maybe · {} declined · {} waiting",
                        p.guests.going, p.guests.maybe, p.guests.declined, p.guests.waiting
                    )
                })
            }))
            .child(
                show(
                    move || p.with(|p| p.status == RsvpCardStatus::Ready),
                    move || {
                        column()
                            .child(
                                column()
                                    .role(Role::Group)
                                    .aria_label("Calendar around invitation")
                                    .child(calendar_ruler(p))
                                    .child(line(move || {
                                        p.with(|p| {
                                            let clashes = p
                                                .calendar
                                                .iter()
                                                .filter(|e| overlap(p.start, p.end, e.start, e.end))
                                                .map(|e| e.title.as_str())
                                                .collect::<Vec<_>>();
                                            if clashes.is_empty() {
                                                "No conflicts".into()
                                            } else {
                                                format!("Conflicts with {}", clashes.join(", "))
                                            }
                                        })
                                    })),
                            )
                            .child(
                                row().role(Role::Group).aria_label("Reply").children(
                                    [
                                        (RsvpCardReply::Going, "Going"),
                                        (RsvpCardReply::Maybe, "Maybe"),
                                        (RsvpCardReply::Declined, "Decline"),
                                    ]
                                    .map(|(answer, label)| {
                                        toggle(
                                            "rsvp-card-reply",
                                            move || label.to_owned(),
                                            move || chosen() == Some(answer),
                                            move || {
                                                if state() && chosen() != Some(answer) && reply_press.take() {
                                                    let (controlled, callback) =
                                                        source.now(|p| (p.reply.is_some(), p.on_reply.clone()));
                                                    if !controlled {
                                                        reply.set(Some(answer));
                                                    }
                                                    if let Some(f) = callback {
                                                        let _ = f.call(answer);
                                                    }
                                                }
                                            },
                                        )
                                        .disabled(move || !state())
                                    }),
                                ),
                            )
                            .child(
                                show(
                                    move || p.with(|p| p.proposal.is_some()),
                                    move || {
                                        column()
                                            .child(line(move || {
                                                p.with(|p| {
                                                    p.proposal.as_ref().map_or_else(String::new, |s| {
                                                        format!("Proposed {}", date(s.start, s.end))
                                                    })
                                                })
                                            }))
                                            .child(show(
                                                move || p.with(|p| p.on_withdraw.is_some()),
                                                move || {
                                                    action(
                                                        "rsvp-card-withdraw",
                                                        || "Withdraw proposal".into(),
                                                        move || {
                                                            if state()
                                                                && let Some(f) = source.now(|p| p.on_withdraw.clone())
                                                            {
                                                                let _ = f.call(());
                                                            }
                                                        },
                                                    )
                                                    .disabled(move || !state())
                                                },
                                            ))
                                    },
                                )
                                .or_else(move || {
                                    column()
                                        .child(show(
                                            move || p.with(|p| p.on_propose.is_some()),
                                            move || {
                                                action(
                                                    "rsvp-card-propose",
                                                    move || p.with(|p| p.propose_label.clone()),
                                                    move || {
                                                        if state() {
                                                            panel.set(!panel.get_untracked());
                                                        }
                                                    },
                                                )
                                                .disabled(move || !state())
                                            },
                                        ))
                                        .child(show(
                                            move || panel.get(),
                                            move || {
                                                column()
                                                    .child(
                                                        row()
                                                            .role(Role::RadioGroup)
                                                            .aria_label("Times to propose")
                                                            .on_key_down(move |ev| {
                                                                let prev = match ev.key {
                                                                    Key::Named(
                                                                        NamedKey::ArrowLeft | NamedKey::ArrowUp,
                                                                    ) => true,
                                                                    Key::Named(
                                                                        NamedKey::ArrowRight | NamedKey::ArrowDown,
                                                                    ) => false,
                                                                    Key::Named(NamedKey::Escape) => {
                                                                        panel.set(false);
                                                                        return true;
                                                                    }
                                                                    _ => return false,
                                                                };
                                                                slots.with(|s| {
                                                                    let index = picked()
                                                                        .and_then(|t| {
                                                                            s.iter().position(|o| o.start == t.start)
                                                                        })
                                                                        .unwrap_or_default();
                                                                    if let Some(t) =
                                                                        s.get(move_index(index, s.len(), prev))
                                                                    {
                                                                        selection.set(Some(t.start));
                                                                    }
                                                                });
                                                                true
                                                            })
                                                            .child(each(
                                                                move || slots.get(),
                                                                |t| (t.start, t.end),
                                                                move |item| {
                                                                    let (start, end) = item.key();
                                                                    toggle(
                                                                        "rsvp-card-time",
                                                                        move || date(start, end),
                                                                        move || {
                                                                            picked().is_some_and(|s| {
                                                                                s.start == start && s.end == end
                                                                            })
                                                                        },
                                                                        move || selection.set(Some(start)),
                                                                    )
                                                                    .role(Role::RadioButton)
                                                                },
                                                            )),
                                                    )
                                                    .child(show(
                                                        move || slots.with(Vec::is_empty),
                                                        || line(|| "No available alternative times".into()),
                                                    ))
                                                    .child(
                                                        action(
                                                            "rsvp-card-send-proposal",
                                                            || "Send proposal".into(),
                                                            move || {
                                                                if state()
                                                                    && let Some(t) = picked()
                                                                    && let Some(f) =
                                                                        source.now(|p| p.on_propose.clone())
                                                                    && send.take()
                                                                {
                                                                    panel.set(false);
                                                                    let _ = f.call(t);
                                                                }
                                                            },
                                                        )
                                                        .disabled(move || {
                                                            !state() || picked().is_none() || send.held()
                                                        }),
                                                    )
                                            },
                                        ))
                                }),
                            )
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || {
                            p.with(|p| match p.status {
                                RsvpCardStatus::Ready => String::new(),
                                RsvpCardStatus::Loading => "Loading invitation".into(),
                                RsvpCardStatus::Error => "Invitation unavailable".into(),
                                RsvpCardStatus::Cancelled => "Event cancelled".into(),
                            })
                        }))
                        .child(show(
                            move || p.with(|p| p.status == RsvpCardStatus::Error && p.on_retry.is_some()),
                            move || {
                                action(
                                    "rsvp-card-retry",
                                    || "Retry".into(),
                                    move || {
                                        if let Some(f) = source.now(|p| p.on_retry.clone()) {
                                            let _ = f.call(());
                                        }
                                    },
                                )
                            },
                        ))
                }),
            )
            .child(super::widget_skeletons::status("rsvp-card-replied", move || {
                chosen().map(|r| format!("Reply: {r:?}"))
            }))
            .into_element()
    })
    .into_element()
}
