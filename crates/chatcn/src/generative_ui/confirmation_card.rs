//! Confirmation card: what an agent wants to do, what it costs and who asked, with one confirm the user presses.
//! Nothing runs until they do. Confirm arms a moment after it becomes available, waits while the summary streams,
//! and a held price counts down and expires.

use std::time::Duration;

use gui::clock::TimerId;
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{
    ActionReply, Pending, block, card_of, format_money_exact, quiet_text, release_on_change, title_text,
};
use crate::agents::parts::{Latest, glyph_layer, use_now};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a confirmation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ConfirmationStatus {
    /// Waiting for the user.
    #[default]
    Pending,
    /// Sent; waiting for the app.
    Confirming,
    /// Done.
    Confirmed,
    /// The app said it failed; the user may try again.
    Failed,
    /// The held price ran out.
    Expired,
    /// The user declined.
    Cancelled,
}

impl ConfirmationStatus {
    /// The status a spec names, if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "pending" | "idle" => Self::Pending,
            "confirming" | "submitting" => Self::Confirming,
            "confirmed" | "done" | "success" => Self::Confirmed,
            "failed" | "error" => Self::Failed,
            "expired" => Self::Expired,
            "cancelled" | "canceled" | "declined" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// One fact of what will happen: "Flight: UA 1532, SFO to JFK".
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ConfirmationDetail {
    /// What it is.
    pub label: String,
    /// Its value.
    pub value: String,
    /// A quiet line under the value.
    pub detail: Option<String>,
}

impl ConfirmationDetail {
    /// `label`: `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            detail: None,
        }
    }

    setters!(detail: Option<String>);
}

/// One priced line.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConfirmationLine {
    /// What it is ("Fare").
    pub label: String,
    /// What it costs, in the card's currency.
    pub amount: f64,
}

// Amounts are finite money; a NaN only makes its row draw again.
impl Eq for ConfirmationLine {}

impl ConfirmationLine {
    /// `label` costing `amount`.
    #[must_use]
    pub fn new(label: impl Into<String>, amount: f64) -> Self {
        Self {
            label: label.into(),
            amount,
        }
    }
}

/// What the card asks the user to confirm.
#[derive(Clone, PartialEq)]
pub struct ConfirmationCardProps {
    /// The question ("Book this flight?").
    pub title: String,
    /// More words.
    pub description: Option<String>,
    /// Who asked ("Requested by the travel agent").
    pub source: Option<String>,
    /// The facts.
    pub details: Vec<ConfirmationDetail>,
    /// Priced lines.
    pub line_items: Vec<ConfirmationLine>,
    /// The total.
    pub total: Option<f64>,
    /// The currency (`USD` when empty).
    pub currency: String,
    /// Terms or the refund policy.
    pub note: Option<String>,
    /// The confirm verb ("Book flight").
    pub confirm_label: String,
    /// The decline verb.
    pub cancel_label: String,
    /// Confirm pressed; answer through the reply (a reference on success, what happened on failure).
    pub on_confirm: Option<Callback<ActionReply>>,
    /// Declined.
    pub on_cancel: Option<Callback<()>>,
    /// Controlled status, for a restored card.
    pub status: Option<ConfirmationStatus>,
    /// The receipt's reference, for a restored card.
    pub reference: Option<String>,
    /// What went wrong, for a restored card.
    pub error: Option<String>,
    /// When the held price runs out, on `gui::clock`'s time.
    pub expires_at: Option<Duration>,
    /// The summary is still arriving: confirm waits.
    pub streaming: bool,
    /// How long confirm waits after it becomes available before it takes a press.
    pub arm_delay: Duration,
}

impl Default for ConfirmationCardProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: None,
            source: None,
            details: Vec::new(),
            line_items: Vec::new(),
            total: None,
            currency: String::new(),
            note: None,
            confirm_label: "Confirm".to_owned(),
            cancel_label: "Cancel".to_owned(),
            on_confirm: None,
            on_cancel: None,
            status: None,
            reference: None,
            error: None,
            expires_at: None,
            streaming: false,
            arm_delay: Duration::from_millis(600),
        }
    }
}

impl ConfirmationCardProps {
    /// A card asking `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        title: String,
        description: Option<String>,
        source: Option<String>,
        details: Vec<ConfirmationDetail>,
        line_items: Vec<ConfirmationLine>,
        total: Option<f64>,
        currency: String,
        note: Option<String>,
        confirm_label: String,
        cancel_label: String,
        status: Option<ConfirmationStatus>,
        reference: Option<String>,
        error: Option<String>,
        expires_at: Option<Duration>,
        streaming: bool,
        arm_delay: Duration,
    );

    /// Confirming calls `f` with the reply to answer.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_confirm = Some(Callback::new(f));
        self
    }

    /// Declining calls `f`.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }
}

/// "9:42" for what is left.
fn left_words(left: Duration) -> String {
    let s = left.as_secs().saturating_add(u64::from(left.subsec_nanos() > 0));
    format!("{}:{:02}", s / 60, s % 60)
}

/// A confirmation card showing `props` (a value, or a closure).
pub fn confirmation_card<M>(props: impl IntoValue<ConfirmationCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let own = Signal::new(ConfirmationStatus::Pending);
        // The clock runs until the card settles: a confirm under way can still fail after the deadline, and
        // then the card is expired, not open again.
        let ticking = move || {
            data.with(|p| p.expires_at.is_some())
                && matches!(
                    own.get(),
                    ConfirmationStatus::Pending | ConfirmationStatus::Confirming | ConfirmationStatus::Failed
                )
        };
        let now = use_now(Duration::from_secs(1), ticking);
        // Past the deadline by the clock itself, whatever the ticker last said (it can lag by up to a second).
        let past_deadline = move || {
            data.with(|p| p.expires_at)
                .is_some_and(|at| now.get() >= at || gui::untrack(gui::clock::current_time) >= at)
        };
        let _answer = gui::watch(
            move || pending.get(),
            move |p: &Pending, _| match p {
                Pending::Busy(_) => own.set(ConfirmationStatus::Confirming),
                Pending::Done(_) => own.set(ConfirmationStatus::Confirmed),
                Pending::Failed(_) => own.set(ConfirmationStatus::Failed),
                // A confirm let go (the controlled status changed): open again.
                Pending::Idle => own.set(ConfirmationStatus::Pending),
            },
        );
        let expired =
            move || past_deadline() && matches!(own.get(), ConfirmationStatus::Pending | ConfirmationStatus::Failed);
        release_on_change(move || data.with(|p| p.status), pending);
        let status = move || {
            data.with(|p| p.status).unwrap_or_else(|| {
                if expired() {
                    ConfirmationStatus::Expired
                } else {
                    own.get()
                }
            })
        };
        let open = move || matches!(status(), ConfirmationStatus::Pending | ConfirmationStatus::Failed);
        let streaming = move || data.with(|p| p.streaming);
        // Confirm arms `arm_delay` after it becomes available (mounted, done streaming, open), so a card that
        // streams in under the pointer cannot take a click meant for something else.
        let armed = Signal::new(false);
        let timer: Signal<Option<TimerId>> = Signal::new(None);
        let ready = move || (open() && !streaming(), data.with(|p| p.arm_delay));
        let arm = move |(ready, delay): &(bool, Duration)| {
            if let Some(t) = timer.get_untracked() {
                gui::clock::cancel(t);
                timer.set(None);
            }
            if !*ready {
                armed.set(false);
            } else if delay.is_zero() {
                armed.set(true);
            } else if !armed.get_untracked() {
                let t = gui::clock::after(*delay, move || {
                    if armed.is_alive() && timer.is_alive() {
                        armed.set(true);
                        timer.set(None);
                    }
                });
                timer.set(Some(t));
            }
        };
        // A watch runs on changes only: the state it mounts in arms here.
        arm(&gui::untrack(ready));
        let _arm = gui::watch(ready, move |r: &(bool, Duration), _| arm(r));
        gui::on_cleanup(move || {
            if let Some(t) = timer.is_alive().then(|| timer.get_untracked()).flatten() {
                gui::clock::cancel(t);
            }
        });
        // An unanswered confirm holds the card even when the caller controls its status.
        let busy = move || status() == ConfirmationStatus::Confirming || matches!(pending.get(), Pending::Busy(_));
        let confirm = move || {
            if !gui::untrack(|| armed.get() && open() && !streaming() && !busy() && !past_deadline()) {
                return;
            }
            match latest.now(|p| p.on_confirm.clone()) {
                Some(cb) => {
                    let reply = ActionReply::start(pending, attempts);
                    let _ = cb.call(reply);
                }
                None => own.set(ConfirmationStatus::Confirmed),
            }
        };
        let cancel = move || {
            if gui::untrack(busy) {
                return;
            }
            own.set(ConfirmationStatus::Cancelled);
            if let Some(cb) = latest.now(|p| p.on_cancel.clone()) {
                let _ = cb.call(());
            }
        };
        let reference = move || {
            data.with(|p| p.reference.clone()).or_else(|| match pending.get() {
                Pending::Done(r) => r,
                _ => None,
            })
        };
        let error = move || {
            data.with(|p| p.error.clone()).or_else(|| match pending.get() {
                Pending::Failed(m) => Some(m),
                _ => None,
            })
        };
        let status_words = move || match status() {
            _ if streaming() => "Preparing the details".to_owned(),
            ConfirmationStatus::Pending => match data.with(|p| p.expires_at) {
                Some(at) => format!("Held for {}", left_words(at.saturating_sub(now.get()))),
                None => "Needs your confirmation".to_owned(),
            },
            ConfirmationStatus::Confirming => "Confirming".to_owned(),
            ConfirmationStatus::Confirmed => match reference() {
                Some(r) => format!("Confirmed \u{b7} {r}"),
                None => "Confirmed".to_owned(),
            },
            ConfirmationStatus::Failed => "Didn't go through".to_owned(),
            ConfirmationStatus::Expired => "This price expired. Ask for a new quote.".to_owned(),
            ConfirmationStatus::Cancelled => "Cancelled. Nothing was done.".to_owned(),
        };
        let tone = move || {
            let s = c.get();
            match status() {
                ConfirmationStatus::Confirmed => s.status.green.fg,
                ConfirmationStatus::Failed => s.status.red.fg,
                ConfirmationStatus::Expired => s.status.amber.fg,
                _ => s.fg_muted,
            }
        };
        card_of(c, "confirmation-card", || false, 16.0)
            // Its details still streaming in (`aria-busy`).
            .aria_busy(streaming)
            .gap(14.0)
            .width(pct(100.0))
            .max_width(440.0)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .child(title_text(c, "confirmation-card-title", move || {
                        data.with(|p| p.title.clone())
                    }))
                    .child(show(
                        move || data.with(|p| p.description.is_some()),
                        move || {
                            quiet_text(c, "confirmation-card-description", move || {
                                data.with(|p| p.description.clone().unwrap_or_default())
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.source.is_some()),
                        move || {
                            text_bound(move || data.with(|p| p.source.clone().unwrap_or_default()))
                                .named("confirmation-card-source")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                        },
                    )),
            )
            .child(
                div()
                    .named("confirmation-card-status")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .display(Display::Flex)
                    .gap(8.0)
                    .align_items(Align::Center)
                    .text_size(13.0)
                    .text_color(tone)
                    .child(
                        div()
                            .position(Position::Relative)
                            .width(14.0)
                            .height(14.0)
                            .flex_shrink(0.0)
                            .aria_hidden(true)
                            .child(dynamic_view(status, {
                                let first = std::rc::Rc::new(std::cell::Cell::new(false));
                                move |s: &ConfirmationStatus| {
                                    let glyph = match s {
                                        ConfirmationStatus::Pending => Icon::Clock,
                                        ConfirmationStatus::Confirming => Icon::LoaderCircle,
                                        ConfirmationStatus::Confirmed => Icon::CircleCheck,
                                        ConfirmationStatus::Failed => Icon::CircleAlert,
                                        ConfirmationStatus::Expired => Icon::TriangleAlert,
                                        ConfirmationStatus::Cancelled => Icon::CircleX,
                                    };
                                    glyph_layer("confirmation-card-status-icon", first.replace(true))
                                        .child(icon(glyph).size(14.0))
                                        .into_element()
                                }
                            })),
                    )
                    .child(text_bound(status_words).named("confirmation-card-status-words")),
            )
            .child(summary(c, data))
            .child(show(
                move || status() == ConfirmationStatus::Failed && error().is_some(),
                move || {
                    div()
                        .named("confirmation-card-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .gap(8.0)
                        .align_items(Align::Start)
                        .padding(10.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().status.red.bg)
                        .text_size(13.0)
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
                        .child(text_bound(move || error().unwrap_or_default()))
                },
            ))
            .child(show(
                move || data.with(|p| p.note.is_some()),
                move || {
                    quiet_text(c, "confirmation-card-note", move || {
                        data.with(|p| p.note.clone().unwrap_or_default())
                    })
                    .text_size(12.0)
                },
            ))
            .child(show(
                move || {
                    matches!(
                        status(),
                        ConfirmationStatus::Pending | ConfirmationStatus::Failed | ConfirmationStatus::Confirming
                    )
                },
                move || {
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .justify_content(Justify::End)
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("confirmation-card-cancel")
                                .into_div()
                                .aria_label(move || Some(data.with(|p| p.cancel_label.clone())))
                                .disabled(busy)
                                .child(text_bound(move || data.with(|p| p.cancel_label.clone())))
                                .on_click(move |_| cancel()),
                        )
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("confirmation-card-confirm")
                                .into_div()
                                .position(Position::Relative)
                                .aria_label(move || Some(data.with(|p| p.confirm_label.clone())))
                                .unavailable(move || !armed.get() || streaming() || busy())
                                .child(
                                    text_bound(move || data.with(|p| p.confirm_label.clone()))
                                        .opacity(move || if busy() { 0.0 } else { 1.0 }),
                                )
                                .child(show(busy, || {
                                    div()
                                        .position(Position::Absolute)
                                        .inset(0.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .child(shadcn::spinner().size(14.0))
                                }))
                                .on_click(move |_| confirm()),
                        )
                },
            ))
    })
    .into_element()
}

/// The facts and the priced lines, with a reserved row while the summary streams.
fn summary(c: ChatcnHandle, data: Computed<ConfirmationCardProps>) -> Div {
    let money = move |v: f64| format_money_exact(v, &data.with(|p| p.currency.clone()));
    div()
        .named("confirmation-card-summary")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_top(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(13.0)
        .child(each(
            move || data.with(|p| p.details.clone()),
            |d: &ConfirmationDetail| d.label.clone(),
            move |row| {
                div()
                    .named("confirmation-card-detail")
                    .display(Display::Flex)
                    .gap(12.0)
                    .child(
                        text_bound(move || row.with_item(|d| d.label.clone()))
                            .width(96.0)
                            .flex_shrink(0.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .min_width(0.0)
                            .child(text_bound(move || row.with_item(|d| d.value.clone())).font_weight(500))
                            .child(show(
                                move || row.with_item(|d| d.detail.is_some()),
                                move || {
                                    text_bound(move || row.with_item(|d| d.detail.clone().unwrap_or_default()))
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            )),
                    )
            },
        ))
        .child(each(
            move || data.with(|p| p.line_items.iter().cloned().enumerate().collect::<Vec<_>>()),
            |(i, _): &(usize, ConfirmationLine)| *i,
            move |row| {
                div()
                    .named("confirmation-card-line")
                    .display(Display::Flex)
                    .justify_content(Justify::Between)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || row.with_item(|(_, l)| l.label.clone())))
                    .child(text_bound(move || row.with_item(|(_, l)| money(l.amount))).tabular_nums(true))
            },
        ))
        .child(show(
            move || data.with(|p| p.total.is_some()),
            move || {
                div()
                    .named("confirmation-card-total")
                    .display(Display::Flex)
                    .justify_content(Justify::Between)
                    .font_weight(600)
                    .child(gui::text("Total"))
                    .child(text_bound(move || data.with(|p| p.total).map(money).unwrap_or_default()).tabular_nums(true))
            },
        ))
        .child(show(streaming_of(data), move || {
            div()
                .named("confirmation-card-reserved")
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(block(c, None, 14.0))
                .child(block(c, Some(160.0), 14.0))
        }))
}

fn streaming_of(data: Computed<ConfirmationCardProps>) -> impl Fn() -> bool + Copy + 'static {
    move || data.with(|p| p.streaming)
}
