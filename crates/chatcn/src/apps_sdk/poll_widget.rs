//! Poll widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, move_index, row, toggle};
use crate::agents::parts::Latest;
use crate::generative_ui::parts::{ActionReply, Pending, release_on_change};
use gui::Role;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PollWidgetOption {
    /// id value.
    pub id: String,
    /// label value.
    pub label: String,
    /// votes value.
    pub votes: u64,
    /// detail value.
    pub detail: Option<String>,
}
impl PollWidgetOption {
    setters!(id: String, label: String, votes: u64, detail: Option<String>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PollWidgetProps {
    /// question setting.
    pub question: String,
    /// options setting.
    pub options: Vec<PollWidgetOption>,
    /// author setting.
    pub author: Option<String>,
    /// closes in setting.
    pub closes_in: Option<String>,
    /// anonymous setting.
    pub anonymous: bool,
    /// max choices setting.
    pub max_choices: usize,
    /// vote setting.
    pub vote: Option<Option<Vec<String>>>,
    /// default vote setting.
    pub default_vote: Option<Vec<String>>,
    /// on vote setting.
    pub on_vote: Option<Callback<Vec<String>, Result<(), String>>>,
    /// on close setting.
    pub on_close: Option<Callback<(), Result<(), String>>>,
    /// Vote handler that can finish later.
    pub on_vote_request: Option<Callback<(Vec<String>, ActionReply)>>,
    /// Close handler that can finish later.
    pub on_close_request: Option<Callback<ActionReply>>,
    /// peek setting.
    pub peek: bool,
    /// status setting.
    pub status: PollWidgetStatus,
    /// vote error setting.
    pub vote_error: Option<String>,
    /// locale setting.
    pub locale: String,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// on expand setting.
    pub on_expand: Option<Callback<(), ()>>,
    /// disabled setting.
    pub disabled: bool,
    /// vote label setting.
    pub vote_label: String,
    /// results label setting.
    pub results_label: String,
    /// close label setting.
    pub close_label: String,
}
impl Default for PollWidgetProps {
    fn default() -> Self {
        Self {
            question: "Poll".to_owned(),
            options: Default::default(),
            author: Default::default(),
            closes_in: Default::default(),
            anonymous: Default::default(),
            max_choices: 1,
            vote: Default::default(),
            default_vote: Default::default(),
            on_vote: None,
            on_close: None,
            on_vote_request: None,
            on_close_request: None,
            peek: true,
            status: Default::default(),
            vote_error: Default::default(),
            locale: "en".to_owned(),
            on_retry: None,
            on_expand: None,
            disabled: Default::default(),
            vote_label: "Vote".to_owned(),
            results_label: "See results".to_owned(),
            close_label: "Close poll".to_owned(),
        }
    }
}
impl PollWidgetProps {
    /// Send a vote and report its eventual outcome.
    #[must_use]
    pub fn on_vote_request(mut self, f: impl Fn(Vec<String>, ActionReply) + 'static) -> Self {
        self.on_vote_request = Some(Callback::new(move |(ids, reply)| f(ids, reply)));
        self
    }
    /// Close the poll and report the outcome.
    #[must_use]
    pub fn on_close_request(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_close_request = Some(Callback::new(f));
        self
    }
    setters!(question: String, options: Vec<PollWidgetOption>, author: Option<String>, closes_in: Option<String>, anonymous: bool, max_choices: usize, vote: Option<Option<Vec<String>>>, default_vote: Option<Vec<String>>, peek: bool, status: PollWidgetStatus, vote_error: Option<String>, locale: String, disabled: bool, vote_label: String, results_label: String, close_label: String);
    /// Install the on vote handler.
    #[must_use]
    pub fn on_vote(mut self, f: impl Fn(Vec<String>) -> Result<(), String> + 'static) -> Self {
        self.on_vote = Some(Callback::new(f));
        self
    }
    /// Install the on close handler.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn() -> Result<(), String> + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on expand handler.
    #[must_use]
    pub fn on_expand(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expand = Some(Callback::new(move |()| f()));
        self
    }
}

/// Poll lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PollWidgetStatus {
    /// Accepts votes.
    #[default]
    Open,
    /// Results only.
    Closed,
    /// Fetching.
    Loading,
    /// Fetch failed.
    Error,
}

/// Build the poll widget.
pub fn poll_widget<M>(props: impl IntoValue<PollWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let local = Signal::new(gui::untrack(|| p.with(|p| p.default_vote.clone())));
        let picks = Signal::new(Vec::<String>::new());
        let peek = Signal::new(false);
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let closing = Signal::new(false);
        let blocked = move || {
            pending.with(|s| {
                matches!(s, Pending::Busy(_))
                    || matches!(s, Pending::Done(_)) && (closing.get() || p.with(|p| p.vote.is_some()))
            })
        };
        release_on_change(move || p.with(|p| (p.status, p.disabled, p.vote.clone())), pending);
        let _acknowledged = gui::watch(
            move || p.with(|p| (p.status, p.vote.clone())),
            move |_, _| {
                if pending.with_untracked(|s| matches!(s, Pending::Done(_))) {
                    pending.set(Pending::Idle);
                }
            },
        );
        let _rollback = gui::watch(
            move || pending.get(),
            move |state, old| {
                if !closing.get_untracked()
                    && matches!(old, Pending::Busy(_))
                    && matches!(state, Pending::Failed(_) | Pending::Idle)
                    && source.now(|p| p.vote.is_none())
                {
                    local.set(None);
                }
            },
        );
        let c = crate::use_chatcn();
        let vote = move || p.with(|p| p.vote.clone()).unwrap_or_else(|| local.get());
        let ready =
            move || p.with(|p| !p.disabled && p.status == PollWidgetStatus::Open) && !blocked() && vote().is_none();
        let results =
            move || p.with(|p| p.status == PollWidgetStatus::Closed || p.peek && peek.get()) || vote().is_some();
        let selected = move || {
            p.with(|p| {
                let ids = picks.get();
                p.options
                    .iter()
                    .filter(|o| ids.contains(&o.id))
                    .map(|o| o.id.clone())
                    .take(p.max_choices)
                    .collect::<Vec<_>>()
            })
        };
        let pick = move |id: String| {
            if !ready() {
                return;
            }
            let (exists, max) = source.now(|p| (p.options.iter().any(|opt| opt.id == id), p.max_choices));
            if !exists || max == 0 {
                return;
            }
            let mut ids = selected();
            if max == 1 {
                ids = vec![id];
            } else if ids.contains(&id) {
                ids.retain(|s| s != &id);
            } else if ids.len() < max {
                ids.push(id);
            }
            picks.set(ids);
        };
        let submit = move || {
            let ids = selected();
            if !ready() || ids.is_empty() {
                return;
            }
            let (controlled, async_handler, callback) =
                source.now(|p| (p.vote.is_some(), p.on_vote_request.clone(), p.on_vote.clone()));
            if async_handler.is_none() && callback.is_none() {
                return;
            }
            closing.set(false);
            let reply = ActionReply::start(pending, attempts);
            if !controlled {
                local.set(Some(ids.clone()));
            }
            if let Some(f) = async_handler {
                if f.call((ids, reply)).is_none() {
                    reply.failed("Voting is unavailable");
                }
            } else if let Some(f) = callback {
                match f.call(ids) {
                    Some(Ok(())) => reply.done(None),
                    Some(Err(reason)) => reply.failed(reason),
                    None => reply.failed("Voting is unavailable"),
                }
            }
            if !controlled && pending.with_untracked(|s| matches!(s, Pending::Failed(_))) {
                local.set(None);
            }
        };
        let tally = Computed::new(move || {
            p.with(|p| {
                let voted = vote().unwrap_or_default();
                let options = p
                    .options
                    .iter()
                    .map(|o| {
                        (
                            o.id.clone(),
                            u128::from(o.votes).saturating_add(u128::from(u8::from(voted.contains(&o.id)))),
                        )
                    })
                    .collect::<Vec<_>>();
                let total = options.iter().map(|(_, n)| n).sum::<u128>();
                let mut shares = options
                    .into_iter()
                    .map(|(id, n)| {
                        let scaled = n.saturating_mul(100);
                        let percent = scaled.checked_div(total).unwrap_or(0);
                        let remainder = scaled.checked_rem(total).unwrap_or(0);
                        (id, n, percent, remainder)
                    })
                    .collect::<Vec<_>>();
                if total > 0 {
                    let left = 100_u128.saturating_sub(shares.iter().map(|(_, _, pct, _)| pct).sum());
                    shares.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));
                    for (_, _, pct, _) in shares.iter_mut().take(usize::try_from(left).unwrap_or_default()) {
                        *pct = pct.saturating_add(1);
                    }
                }
                shares
            })
        });

        card("poll-widget")
            .child(heading(move || p.with(|p| p.question.clone())).line_clamp(2))
            .child(line(move || {
                p.with(|p| {
                    [
                        p.author.clone(),
                        p.closes_in.clone(),
                        p.anonymous.then(|| "Anonymous".to_owned()),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
                })
            }))
            .child(
                show(
                    move || p.with(|p| matches!(p.status, PollWidgetStatus::Open | PollWidgetStatus::Closed)),
                    move || {
                        column()
                            .child(
                                column()
                                    .role(move || {
                                        if p.with(|p| p.max_choices == 1) {
                                            Role::RadioGroup
                                        } else {
                                            Role::Group
                                        }
                                    })
                                    .aria_label(move || p.with(|p| format!("Choose up to {}", p.max_choices)))
                                    .on_key_down(move |event| {
                                        if !ready() || p.with(|p| p.max_choices != 1) {
                                            return false;
                                        }
                                        let prev = match event.key {
                                            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => true,
                                            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => false,
                                            _ => return false,
                                        };
                                        let ids =
                                            p.with(|p| p.options.iter().map(|o| o.id.clone()).collect::<Vec<_>>());
                                        let selected = selected();
                                        let next = selected
                                            .first()
                                            .and_then(|id| ids.iter().position(|o| o == id))
                                            .map_or(0, |i| move_index(i, ids.len(), prev));
                                        if let Some(id) = ids.get(next) {
                                            pick(id.clone());
                                        }
                                        true
                                    })
                                    .child(each(
                                        move || p.with(|p| p.options.clone()),
                                        |o| o.id.clone(),
                                        move |item| {
                                            let id = Signal::new(item.key());
                                            let label = item;
                                            let detail = item;
                                            column()
                                                .child(
                                                    toggle(
                                                        "poll-widget-option",
                                                        move || label.with_item(|opt| opt.label.clone()),
                                                        move || vote().unwrap_or_else(selected).contains(&id.get()),
                                                        move || pick(id.get_untracked()),
                                                    )
                                                    .role(move || {
                                                        if p.with(|p| p.max_choices == 1) {
                                                            Role::RadioButton
                                                        } else {
                                                            Role::CheckBox
                                                        }
                                                    })
                                                    .aria_checked(move || {
                                                        Some(if vote().unwrap_or_else(selected).contains(&id.get()) {
                                                            gui::Toggled::True
                                                        } else {
                                                            gui::Toggled::False
                                                        })
                                                    })
                                                    .disabled(
                                                        move || {
                                                            !ready()
                                                                || p.with(|p| {
                                                                    p.max_choices == 0
                                                                        || p.max_choices > 1
                                                                            && selected().len() >= p.max_choices
                                                                            && !selected().contains(&id.get())
                                                                })
                                                        },
                                                    ),
                                                )
                                                .child(line(move || {
                                                    detail.with_item(|o| o.detail.clone().unwrap_or_default())
                                                }))
                                                .child(show(results, move || {
                                                    let entry = move || {
                                                        tally.with(|entries| {
                                                            entries
                                                                .iter()
                                                                .find(|(key, _, _, _)| *key == id.get())
                                                                .map(|(_, votes, share, _)| (*votes, *share))
                                                                .unwrap_or_default()
                                                        })
                                                    };
                                                    column()
                                                        .child(line(move || {
                                                            let (n, percent) = entry();
                                                            format!("{percent}% · {n} votes")
                                                        }))
                                                        .child(
                                                            gui::div()
                                                                .height(3.0)
                                                                .background(move || c.get().fill_hover)
                                                                .child(
                                                                    gui::div()
                                                                        .height(3.0)
                                                                        .width(move || {
                                                                            pct(f32::from(
                                                                                u8::try_from(entry().1)
                                                                                    .unwrap_or_default(),
                                                                            ))
                                                                        })
                                                                        .background(move || c.get().accent)
                                                                        .aria_hidden(true),
                                                                ),
                                                        )
                                                }))
                                        },
                                    )),
                            )
                            .child(
                                row()
                                    .child(show(
                                        move || {
                                            ready() && p.with(|p| p.on_vote.is_some() || p.on_vote_request.is_some())
                                        },
                                        move || {
                                            action("poll-widget-vote", move || p.with(|p| p.vote_label.clone()), submit)
                                                .disabled(move || selected().is_empty())
                                        },
                                    ))
                                    .child(show(
                                        move || {
                                            p.with(|p| p.peek)
                                                && vote().is_none()
                                                && p.with(|p| p.status == PollWidgetStatus::Open)
                                        },
                                        move || {
                                            action(
                                                "poll-widget-peek",
                                                move || p.with(|p| p.results_label.clone()),
                                                move || peek.set(!peek.get_untracked()),
                                            )
                                        },
                                    ))
                                    .child(show(
                                        move || {
                                            p.with(|p| {
                                                !p.disabled
                                                    && p.status == PollWidgetStatus::Open
                                                    && (p.on_close.is_some() || p.on_close_request.is_some())
                                            })
                                        },
                                        move || {
                                            action(
                                                "poll-widget-close",
                                                move || p.with(|p| p.close_label.clone()),
                                                move || {
                                                    if blocked()
                                                        || !source
                                                            .now(|p| !p.disabled && p.status == PollWidgetStatus::Open)
                                                    {
                                                        return;
                                                    }
                                                    closing.set(true);
                                                    let reply = ActionReply::start(pending, attempts);
                                                    let (async_handler, handler) = source
                                                        .now(|p| (p.on_close_request.clone(), p.on_close.clone()));
                                                    if let Some(f) = async_handler {
                                                        if f.call(reply).is_none() {
                                                            reply.failed("Closing is unavailable");
                                                        }
                                                    } else if let Some(f) = handler {
                                                        match f.call(()) {
                                                            Some(Ok(())) => reply.done(None),
                                                            Some(Err(reason)) => reply.failed(reason),
                                                            None => reply.failed("Closing is unavailable"),
                                                        }
                                                    } else {
                                                        reply.failed("Closing is unavailable");
                                                    }
                                                },
                                            )
                                            .disabled(blocked)
                                        },
                                    )),
                            )
                            .child(show(
                                move || p.with(|p| p.status == PollWidgetStatus::Closed),
                                move || {
                                    line(move || {
                                        let winners = tally.with(|entries| {
                                            let max = entries.iter().map(|(_, n, _, _)| *n).max().unwrap_or_default();
                                            entries
                                                .iter()
                                                .filter(|(_, n, _, _)| *n == max && max > 0)
                                                .map(|(id, _, _, _)| id.clone())
                                                .collect::<Vec<_>>()
                                        });
                                        let labels = p.with(|p| {
                                            p.options
                                                .iter()
                                                .filter(|o| winners.contains(&o.id))
                                                .map(|o| o.label.clone())
                                                .collect::<Vec<_>>()
                                        });
                                        match labels.len() {
                                            0 => "Poll closed · no votes".into(),
                                            1 => format!("Winner · {}", labels.join("")),
                                            _ => format!("Tie · {}", labels.join(", ")),
                                        }
                                    })
                                },
                            ))
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || {
                            p.with(|p| {
                                if p.status == PollWidgetStatus::Loading {
                                    "Loading poll".into()
                                } else {
                                    "Poll unavailable".into()
                                }
                            })
                        }))
                        .child(show(
                            move || p.with(|p| p.status == PollWidgetStatus::Error && p.on_retry.is_some()),
                            move || {
                                action(
                                    "poll-widget-retry",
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
            .child(show(
                move || p.with(|p| p.on_expand.is_some()),
                move || {
                    action(
                        "poll-widget-expand",
                        || "Expand".into(),
                        move || {
                            if let Some(f) = source.now(|p| p.on_expand.clone()) {
                                let _ = f.call(());
                            }
                        },
                    )
                },
            ))
            .child(super::widget_skeletons::status("poll-widget-error", move || {
                p.with(|p| p.vote_error.clone()).or_else(|| {
                    pending.with(|s| match s {
                        Pending::Busy(_) => Some(if closing.get() {
                            "Closing poll…".into()
                        } else {
                            "Saving vote…".into()
                        }),
                        Pending::Failed(reason) => Some(reason.clone()),
                        _ => None,
                    })
                })
            }))
            .into_element()
    })
    .into_element()
}
