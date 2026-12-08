//! Transfer a thread with a summary and an undo deadline.

use super::presence_stack::{CollabMember, PresenceState, action, avatar, column, muted, panel, row, windowed_with};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, Signal, TextField, Toggled, clock, text_bound};
use std::time::Duration;

/// A teammate's availability and workload.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandoffCandidate {
    /// Intended receiver.
    pub member: CollabMember,
    /// Availability.
    pub presence: PresenceState,
    /// Additional availability information.
    pub note: Option<String>,
    /// Current workload.
    pub load: Option<String>,
}
/// The handoff lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandoffStatus {
    /// Choosing the recipient.
    #[default]
    Idle,
    /// Saving the handoff.
    Sending,
    /// Waiting for acceptance.
    Sent,
    /// A teammate accepted.
    Accepted,
    /// A teammate declined.
    Declined,
}
/// Data handed to the receiver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffRequest {
    /// Recipient.
    pub to: CollabMember,
    /// Context for the next owner.
    pub summary: String,
    /// Attach recent messages.
    pub include_history: bool,
    /// Keep the sender on the thread.
    pub stay: bool,
}
/// Request and one-shot completion callback.
pub type HandoffSubmission = (HandoffRequest, Callback<Result<(), String>>);

/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffTeammateLabels {
    /// Text for title.
    pub title: String,
    /// Text for to.
    pub to: String,
    /// Text for summary.
    pub summary: String,
    /// Text for drafted.
    pub drafted: String,
    /// Text for drafting.
    pub drafting: String,
    /// Text for history.
    pub history: String,
    /// Text for stay.
    pub stay: String,
    /// Text for send.
    pub send: String,
    /// Text for sending.
    pub sending: String,
    /// Text for sent.
    pub sent: String,
    /// Text for accepted.
    pub accepted: String,
    /// Text for declined.
    pub declined: String,
    /// Text for undo.
    pub undo: String,
    /// Text for cancel.
    pub cancel: String,
    /// Text for another.
    pub another: String,
    /// Text for failed.
    pub failed: String,
}
impl Default for HandoffTeammateLabels {
    fn default() -> Self {
        Self {
            title: "Hand off thread".into(),
            to: "To".into(),
            summary: "Summary".into(),
            drafted: "Drafted by".into(),
            drafting: "Drafting a summary".into(),
            history: "Include recent messages".into(),
            stay: "Stay on the thread".into(),
            send: "Hand off".into(),
            sending: "Sending".into(),
            sent: "Handoff sent".into(),
            accepted: "Accepted".into(),
            declined: "Declined".into(),
            undo: "Undo".into(),
            cancel: "Cancel".into(),
            another: "Pick another".into(),
            failed: "Handoff failed".into(),
        }
    }
}
/// Configures HandoffTeammate.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HandoffTeammateProps {
    /// The from setting.
    pub from: CollabMember,
    /// The teammates setting.
    pub teammates: Vec<HandoffCandidate>,
    /// The value setting.
    pub value: Bind<Option<String>>,
    /// The summary setting.
    pub summary: Bind<String>,
    /// The summary by setting.
    pub summary_by: Option<CollabMember>,
    /// The summarizing setting.
    pub summarizing: bool,
    /// The history count setting.
    pub history_count: usize,
    /// The status setting.
    pub status: Option<HandoffStatus>,
    /// The accepted at setting.
    pub accepted_at: Option<String>,
    /// The decline reason setting.
    pub decline_reason: Option<String>,
    /// The on handoff setting.
    pub on_handoff: Option<Callback<HandoffSubmission>>,
    /// The undo seconds setting.
    pub undo_seconds: u64,
    /// The on undo setting.
    pub on_undo: Option<Callback<()>>,
    /// The on cancel setting.
    pub on_cancel: Option<Callback<()>>,
    /// The on pick another setting.
    pub on_pick_another: Option<Callback<()>>,
    /// The loading setting.
    pub loading: bool,
    /// Localized wording.
    pub labels: HandoffTeammateLabels,
}
impl Default for HandoffTeammateProps {
    fn default() -> Self {
        Self {
            from: Default::default(),
            teammates: Default::default(),
            value: Default::default(),
            summary: Default::default(),
            summary_by: Default::default(),
            summarizing: Default::default(),
            history_count: Default::default(),
            status: Default::default(),
            accepted_at: Default::default(),
            decline_reason: Default::default(),
            on_handoff: Default::default(),
            undo_seconds: 10,
            on_undo: Default::default(),
            on_cancel: Default::default(),
            on_pick_another: Default::default(),
            loading: Default::default(),
            labels: HandoffTeammateLabels::default(),
        }
    }
}
impl HandoffTeammateProps {
    setters!(from: CollabMember, teammates: Vec<HandoffCandidate>, value: Bind<Option<String>>, summary: Bind<String>, summary_by: Option<CollabMember>, summarizing: bool, history_count: usize, status: Option<HandoffStatus>, accepted_at: Option<String>, decline_reason: Option<String>, on_handoff: Option<Callback<HandoffSubmission>>, undo_seconds: u64, on_undo: Option<Callback<()>>, on_cancel: Option<Callback<()>>, on_pick_another: Option<Callback<()>>, loading: bool, labels: HandoffTeammateLabels);
}

impl HandoffTeammateProps {
    /// Initial recipient.
    pub fn default_value(self, id: Option<String>) -> Self {
        self.value(Bind::default_value(id))
    }
    /// Initial summary.
    pub fn default_summary(self, summary: impl Into<String>) -> Self {
        self.summary(Bind::default_value(summary.into()))
    }
}

/// Render an editable handoff and guard its one-shot send and undo actions.
pub fn handoff_teammate<M>(props: impl IntoValue<HandoffTeammateProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let chosen = use_model(initial.value);
        let summary = use_model(initial.summary);
        let field = TextField::new(summary.get_untracked().unwrap_or_default());
        let _from_owner = gui::watch(
            move || summary.get().unwrap_or_default(),
            move |s, _| field.set_text(s.clone()),
        );
        let _to_owner = gui::watch(
            move || field.text(),
            move |s, _| {
                if summary.get_untracked().as_ref() != Some(s) {
                    summary.set(s.clone());
                }
            },
        );
        let local = Signal::new(HandoffStatus::Idle);
        let in_flight = Signal::new(None::<u64>);
        let reported = Signal::new(false);
        let serial = Signal::new(0_u64);
        let error = Signal::new(None::<String>);
        let include = Signal::new(true);
        let stay = Signal::new(true);
        let landed = Signal::new(None::<Duration>);
        let sent_since = Signal::new(None::<Duration>);
        let undone = Signal::new(false);
        let expired = Signal::new(false);
        let timer = std::rc::Rc::new(std::cell::Cell::new(None));
        let stop_timer = timer.clone();
        let undo_timer = timer.clone();
        gui::on_unmounted(move || {
            if let Some(timer) = stop_timer.take() {
                clock::cancel(timer);
            }
        });
        let status = move || data.with(|p| p.status).unwrap_or_else(|| local.get());
        let _controlled_status = gui::watch(
            move || data.with(|p| p.status),
            move |new, _| {
                reported.set(false);
                if new.is_some_and(|status| status != HandoffStatus::Sending) {
                    in_flight.set(None);
                }
            },
        );
        let undo_start = move |status, seconds| {
            if let Some(id) = timer.take() {
                clock::cancel(id);
            }
            if status != HandoffStatus::Sent {
                sent_since.set(None);
                landed.set(None);
                undone.set(false);
                expired.set(true);
            } else if !undone.get_untracked() {
                let now = clock::current_time();
                let start = sent_since.get_untracked().unwrap_or(now);
                sent_since.set(Some(start));
                let deadline = start.saturating_add(Duration::from_secs(seconds));
                landed.set(Some(deadline));
                expired.set(now >= deadline);
                if now < deadline {
                    timer.set(Some(clock::after(deadline.saturating_sub(now), move || {
                        expired.set(true)
                    })));
                }
            }
        };
        let at_mount = undo_start.clone();
        gui::on_mounted(move || at_mount(status(), data.with(|p| p.undo_seconds)));
        let _deadline = gui::watch(
            move || (status(), data.with(|p| p.undo_seconds)),
            move |&(status, seconds), _| undo_start(status, seconds),
        );
        let options = Computed::new(move || data.with(|p| p.teammates.clone()));
        let selected = Computed::new(move || {
            let id = chosen.get().flatten();
            options.with(|list| list.iter().find(|m| Some(&m.member.id) == id.as_ref()).cloned())
        });
        let submit = Signal::new(Callback::new(move |()| {
            let p = latest.now(Clone::clone);
            if p.loading
                || p.summarizing
                || status() != HandoffStatus::Idle
                || in_flight.get_untracked().is_some()
                || reported.get_untracked()
                || field.edit.with_untracked(|edit| edit.preedit().is_some())
            {
                return;
            }
            let Some(to) = selected.get_untracked() else {
                return;
            };
            let token = serial.get_untracked().wrapping_add(1);
            serial.set(token);
            in_flight.set(Some(token));
            error.set(None);
            local.set(HandoffStatus::Sending);
            let req = HandoffRequest {
                to: to.member,
                summary: field.text(),
                include_history: p.history_count != 0 && include.get_untracked(),
                stay: stay.get_untracked(),
            };
            let sent = Callback::new(move |result: Result<(), String>| {
                if !in_flight.is_alive() || in_flight.get_untracked() != Some(token) {
                    return;
                }
                in_flight.set(None);
                match result {
                    Ok(()) => {
                        reported.set(latest.now(|p| p.status == Some(HandoffStatus::Idle)));
                        local.set(HandoffStatus::Sent);
                    }
                    Err(message) => {
                        local.set(HandoffStatus::Idle);
                        error.set(Some(message));
                    }
                }
            });
            if let Some(cb) = p.on_handoff {
                cb.call((req, sent));
            } else {
                sent.call(Ok(()));
            }
        }));
        let send = move || {
            submit.get_untracked().call(());
        };
        let c = crate::use_chatcn();
        let list = gui::ListState::new(44.0);
        let handles = gui::Keyed::<String, gui::FocusHandle>::new();
        let owner = gui::Owner::current();
        let chooser = move |key: &gui::KeyEvent| {
            let next = key.is(NamedKey::ArrowDown) || key.is(NamedKey::ArrowRight);
            let previous = key.is(NamedKey::ArrowUp) || key.is(NamedKey::ArrowLeft);
            if !next && !previous {
                return false;
            }
            let current = chosen.get_untracked().flatten();
            let new = options.with_untracked(|items| {
                let i = items.iter().position(|m| Some(&m.member.id) == current.as_ref());
                let pick = match (next, i) {
                    (true, Some(i)) => items.get(i.saturating_add(1)).or_else(|| items.first()),
                    (false, Some(i)) => i.checked_sub(1).and_then(|i| items.get(i)).or_else(|| items.last()),
                    (true, None) => items.first(),
                    (false, None) => items.last(),
                };
                pick.and_then(|m| {
                    items
                        .iter()
                        .position(|item| item.member.id == m.member.id)
                        .map(|index| (m.member.id.clone(), index))
                })
            });
            if let Some((id, index)) = new {
                chosen.set(Some(id.clone()));
                list.scroll_into_view(u64::try_from(index).unwrap_or(u64::MAX));
                if let Some(handle) = handles.peek(&id) {
                    handle.focus();
                } else if let Some(owner) = owner {
                    owner.after_layout(move || {
                        if let Some(handle) = handles.peek(&id) {
                            handle.focus();
                        }
                    });
                }
            }
            true
        };
        panel()
            .named("handoff-teammate")
            .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(600))
            .child(
                row(10.0)
                    .named("handoff-teammate-baton")
                    .aria_hidden(true)
                    .child(avatar(move || data.with(|p| p.from.clone()), 28.0))
                    .child(
                        row(0.0)
                            .height(1.0)
                            .flex_grow(1.0)
                            .position(Position::Relative)
                            .background(move || c.get().border)
                            .child(
                                row(0.0)
                                    .position(Position::Absolute)
                                    .inset(0.0)
                                    .background(move || {
                                        if status() == HandoffStatus::Declined {
                                            c.get().status.red.fg
                                        } else {
                                            c.get().accent
                                        }
                                    })
                                    .origin(Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                                    .scale_x(move || match status() {
                                        HandoffStatus::Idle => 0.0,
                                        HandoffStatus::Sending => 0.6,
                                        _ => 1.0,
                                    })
                                    .when(!crate::motion::reduced(), |line| {
                                        line.transition(Properties::TRANSFORM).duration_ms(280.0)
                                    }),
                            ),
                    )
                    .child(avatar(
                        move || selected.with(|s| s.as_ref().map(|m| m.member.clone()).unwrap_or_default()),
                        28.0,
                    ))
                    .child(show(
                        move || status() == HandoffStatus::Accepted,
                        move || text_bound(|| "✓".to_owned()).animation(crate::motion::swap_in(0.5)),
                    )),
            )
            .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(16.0)))
            .child(show(
                move || !data.with(|p| p.loading) && status() == HandoffStatus::Idle,
                move || {
                    column(8.0)
                        .child(
                            column(4.0)
                                .role(Role::RadioGroup)
                                .aria_label(move || Some(data.with(|p| p.labels.to.clone())))
                                .child(windowed_with(
                                    &list,
                                    options,
                                    |m| &m.member.id,
                                    220.0,
                                    move |m| {
                                        let id = m.with_untracked(|m| m.member.id.clone());
                                        let handle = handles.hold(&id, gui::FocusHandle::new);
                                        let i = gui::Interaction::new();
                                        let checked = move || {
                                            chosen
                                                .with(|id| m.with(|m| id.as_ref() == Some(&m.member.id)))
                                                .unwrap_or(false)
                                        };
                                        row(8.0)
                                            .padding(6.0)
                                            .radius(move || c.get().radius.sm)
                                            .interaction(i)
                                            .track_focus(handle)
                                            .focusable()
                                            .named("handoff-teammate-option")
                                            .role(Role::RadioButton)
                                            .width(pct(100.0))
                                            .tab_stop(move || {
                                                checked()
                                                    || (selected.with(Option::is_none)
                                                        && options.with(|options| {
                                                            options.first().is_some_and(|first| first.member.id == id)
                                                        }))
                                            })
                                            .ring(move || i.focused().then(|| Ring::new(2.0, c.get().accent)))
                                            .background(move || checked().then(|| c.get().fill_active))
                                            .aria_checked(move || {
                                                Some(if checked() { Toggled::True } else { Toggled::False })
                                            })
                                            .on_key_down(chooser)
                                            .on_click(move |_| chosen.set(Some(m.with(|m| m.member.id.clone()))))
                                            .child(avatar(move || m.with(|m| m.member.clone()), 24.0))
                                            .child(text_bound(move || {
                                                m.with(|m| {
                                                    format!(
                                                        "{} {} {} {}",
                                                        m.member.name,
                                                        m.presence.shape(),
                                                        m.load.as_deref().unwrap_or_default(),
                                                        m.note.as_deref().unwrap_or_default()
                                                    )
                                                })
                                            }))
                                    },
                                )),
                        )
                        .child(text_bound(move || data.with(|p| p.labels.summary.clone())))
                        .child(
                            shadcn::textarea()
                                .field(field)
                                .named("handoff-teammate-summary")
                                .map(move |input| {
                                    input.aria_label(move || {
                                        Some(format!(
                                            "{} · {}",
                                            data.with(|p| p.labels.summary.clone()),
                                            selected.with(|m| m
                                                .as_ref()
                                                .map(|m| m.member.name.clone())
                                                .unwrap_or_default())
                                        ))
                                    })
                                }),
                        )
                        .child(muted(move || {
                            data.with(|p| {
                                if p.summarizing {
                                    p.labels.drafting.clone()
                                } else {
                                    p.summary_by
                                        .as_ref()
                                        .map_or(String::new(), |m| format!("{} {}", p.labels.drafted, m.name))
                                }
                            })
                        }))
                        .child(show(
                            move || data.with(|p| p.history_count != 0),
                            move || {
                                let pair = shadcn::ControlLabel::new();
                                row(8.0)
                                    .child(
                                        shadcn::checkbox()
                                            .model(include)
                                            .class(move |node| pair.control(node.named("handoff-teammate-history"))),
                                    )
                                    .child(pair.label(row(0.0).child(text_bound(move || {
                                        data.with(|p| format!("{} ({})", p.labels.history, p.history_count))
                                    }))))
                            },
                        ))
                        .child({
                            let pair = shadcn::ControlLabel::new();
                            row(8.0)
                                .child(
                                    shadcn::checkbox()
                                        .model(stay)
                                        .class(move |node| pair.control(node.named("handoff-teammate-stay"))),
                                )
                                .child(
                                    pair.label(
                                        row(0.0).child(text_bound(move || data.with(|p| p.labels.stay.clone()))),
                                    ),
                                )
                        })
                        .child(
                            row(6.0)
                                .child(show(
                                    move || data.with(|p| p.on_cancel.is_some()),
                                    move || {
                                        action(
                                            "handoff-teammate-cancel",
                                            move || data.with(|p| p.labels.cancel.clone()),
                                            || false,
                                            move || {
                                                if let Some(cb) = latest.now(|p| p.on_cancel.clone()) {
                                                    cb.call(());
                                                }
                                            },
                                        )
                                    },
                                ))
                                .child(action(
                                    "handoff-teammate-send",
                                    move || {
                                        format!(
                                            "{} {}",
                                            data.with(|p| p.labels.send.clone()),
                                            selected.with(|m| m
                                                .as_ref()
                                                .map(|m| m.member.name.clone())
                                                .unwrap_or_default())
                                        )
                                    },
                                    move || {
                                        selected.with(Option::is_none)
                                            || in_flight.with(Option::is_some)
                                            || reported.get()
                                            || data.with(|p| p.summarizing)
                                    },
                                    send,
                                )),
                        )
                },
            ))
            .child(show(
                move || status() != HandoffStatus::Idle,
                move || {
                    let undo_timer = undo_timer.clone();
                    row(8.0)
                        .role(Role::Status)
                        .named("handoff-teammate-status")
                        .child(text_bound(move || {
                            data.with(|p| match status() {
                                HandoffStatus::Sending => p.labels.sending.clone(),
                                HandoffStatus::Sent => p.labels.sent.clone(),
                                HandoffStatus::Accepted => {
                                    format!("{} {}", p.labels.accepted, p.accepted_at.as_deref().unwrap_or_default())
                                }
                                HandoffStatus::Declined => format!(
                                    "{} {}",
                                    p.labels.declined,
                                    p.decline_reason.as_deref().unwrap_or_default()
                                ),
                                HandoffStatus::Idle => String::new(),
                            })
                        }))
                        .child(show(
                            move || {
                                status() == HandoffStatus::Sent && !expired.get() && data.with(|p| p.on_undo.is_some())
                            },
                            move || {
                                let timer = undo_timer.clone();
                                action(
                                    "handoff-teammate-undo",
                                    move || data.with(|p| p.labels.undo.clone()),
                                    || false,
                                    move || {
                                        if status() == HandoffStatus::Sent
                                            && landed.get_untracked().is_some_and(|at| clock::current_time() < at)
                                        {
                                            landed.set(None);
                                            undone.set(true);
                                            if let Some(timer) = timer.take() {
                                                clock::cancel(timer);
                                            }
                                            expired.set(true);
                                            local.set(HandoffStatus::Idle);
                                            if let Some(cb) = latest.now(|p| p.on_undo.clone()) {
                                                cb.call(());
                                            }
                                        }
                                    },
                                )
                            },
                        ))
                        .child(show(
                            move || status() == HandoffStatus::Declined,
                            move || {
                                action(
                                    "handoff-teammate-another",
                                    move || data.with(|p| p.labels.another.clone()),
                                    || false,
                                    move || {
                                        chosen.set(None);
                                        local.set(HandoffStatus::Idle);
                                        if let Some(cb) = latest.now(|p| p.on_pick_another.clone()) {
                                            cb.call(());
                                        }
                                    },
                                )
                            },
                        ))
                },
            ))
            .child(show(
                move || error.with(Option::is_some),
                move || {
                    row(0.0).role(Role::Alert).child(muted(move || {
                        format!(
                            "{} · {}",
                            data.with(|p| p.labels.failed.clone()),
                            error.get().unwrap_or_default()
                        )
                    }))
                },
            ))
    })
    .into_element()
}
