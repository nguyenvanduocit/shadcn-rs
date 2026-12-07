//! Spend approval: an agent asks to spend past a limit. The limit meter is scaled to the request (the part inside
//! the limit quiet, the overrun hatched in amber, a tick at the limit) and the over amount is written out, so the
//! hatch is never the only signal. Approval covers this purchase; a checkbox can raise the limit at the same time.
//! With `expires_in` a countdown runs and the request lapses on its own, saying nothing was charged.

use std::time::Duration;

use gui::clock;
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, ImageSource, Role, Signal, div, icon, image, text_bound};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::parts::{
    ActionReply, Latest, OnePress, Pending, Pic, col, error_line, format_price, money, rise, row, use_now,
};
use crate::generative_ui::parts::{Timer, release_on_change};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What the agent wants to buy.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpendItem {
    /// What it is.
    pub title: String,
    /// The store.
    pub merchant: String,
    /// Its photo.
    pub image: Option<ImageSource>,
    /// A detail: "Navy".
    pub detail: Option<String>,
}

impl SpendItem {
    /// `title` from `merchant`.
    #[must_use]
    pub fn new(title: impl Into<String>, merchant: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            merchant: merchant.into(),
            image: None,
            detail: None,
        }
    }

    setters!(image: Option<ImageSource>, detail: Option<String>);
}

/// Where the request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SpendStatus {
    /// Waiting for an answer.
    #[default]
    Pending,
    /// Approval sent.
    Approving,
    /// Approved.
    Approved,
    /// Declined.
    Declined,
    /// Lapsed.
    Expired,
    /// The approval failed.
    Error,
}

/// What Approve says besides yes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SpendDecision {
    /// Raise the limit to the suggested one as well.
    pub raise_limit: bool,
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SpendApprovalLabels {
    /// "The agent".
    pub agent: String,
    /// "asks to spend".
    pub asks: String,
    /// "over your" ($28.00 over your $100.00 limit).
    pub over_your: String,
    /// "limit per purchase".
    pub limit_per_purchase: String,
    /// "Limit".
    pub limit: String,
    /// "Why".
    pub why: String,
    /// "Also raise my limit to".
    pub raise_to: String,
    /// "Approve".
    pub approve: String,
    /// "Approving".
    pub approving: String,
    /// "Decline".
    pub decline: String,
    /// "Expires in".
    pub expires_in: String,
    /// "Approved. It covers this purchase only."
    pub approved: String,
    /// "Declined. Nothing was charged."
    pub declined: String,
    /// "Expired. Nothing was charged."
    pub expired: String,
    /// "The approval didn't go through. Nothing was charged; try again."
    pub failed: String,
}

impl Default for SpendApprovalLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            agent: s("The agent"),
            asks: s("asks to spend"),
            over_your: s("over your"),
            limit_per_purchase: s("limit per purchase"),
            limit: s("Limit"),
            why: s("Why"),
            raise_to: s("Also raise my limit to"),
            approve: s("Approve"),
            approving: s("Approving"),
            decline: s("Decline"),
            expires_in: s("Expires in"),
            approved: s("Approved. It covers this purchase only."),
            declined: s("Declined. Nothing was charged."),
            expired: s("Expired. Nothing was charged."),
            failed: s("The approval didn't go through. Nothing was charged; try again."),
        }
    }
}

/// A spend request.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpendApprovalProps {
    /// Who asks; default "The agent".
    pub agent: Option<String>,
    /// What it wants to buy.
    pub item: SpendItem,
    /// The request.
    pub amount: f64,
    /// The limit per purchase.
    pub limit: f64,
    /// A raise to offer with the approval.
    pub suggested_limit: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// The agent's words.
    pub reason: Option<String>,
    /// Seconds until it lapses.
    pub expires_in: Option<u64>,
    /// It lapsed.
    pub on_expire: Option<Callback<()>>,
    /// Where it stands, controlled; otherwise it runs itself.
    pub status: Option<SpendStatus>,
    /// Approve: the decision and the reply (`failed` shows the error).
    pub on_approve: Option<Callback<(SpendDecision, ActionReply)>>,
    /// Decline.
    pub on_decline: Option<Callback<()>>,
    /// Every string.
    pub labels: SpendApprovalLabels,
}

impl Default for SpendApprovalProps {
    fn default() -> Self {
        Self {
            agent: None,
            item: SpendItem::default(),
            amount: 0.0,
            limit: 0.0,
            suggested_limit: None,
            currency: "USD".to_owned(),
            reason: None,
            expires_in: None,
            on_expire: None,
            status: None,
            on_approve: None,
            on_decline: None,
            labels: SpendApprovalLabels::default(),
        }
    }
}

impl SpendApprovalProps {
    /// A request for `amount` on `item` against `limit`.
    #[must_use]
    pub fn new(item: SpendItem, amount: f64, limit: f64) -> Self {
        Self {
            item,
            amount,
            limit,
            ..Self::default()
        }
    }

    setters!(
        agent: Option<String>,
        item: SpendItem,
        amount: f64,
        limit: f64,
        suggested_limit: Option<f64>,
        currency: String,
        reason: Option<String>,
        expires_in: Option<u64>,
        status: Option<SpendStatus>,
        labels: SpendApprovalLabels,
    );

    /// Lapsing calls `f`.
    #[must_use]
    pub fn on_expire(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expire = Some(Callback::new(move |()| f()));
        self
    }

    /// Approve calls `f` with the decision and the reply.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn(SpendDecision, ActionReply) + 'static) -> Self {
        self.on_approve = Some(Callback::new(move |(d, r)| f(d, r)));
        self
    }

    /// Decline calls `f`.
    #[must_use]
    pub fn on_decline(mut self, f: impl Fn() + 'static) -> Self {
        self.on_decline = Some(Callback::new(move |()| f()));
        self
    }

    /// The request line: "Shopping agent asks to spend $128.00".
    #[must_use]
    pub fn request_words(&self) -> String {
        let who = self.agent.clone().unwrap_or_else(|| self.labels.agent.clone());
        format!(
            "{who} {} {}",
            self.labels.asks,
            format_price(self.amount, &self.currency)
        )
    }

    /// The overrun line, when over: "$28.00 over your $100.00 limit per purchase".
    #[must_use]
    pub fn over_words(&self) -> Option<String> {
        let over = self.amount - self.limit;
        (over > 0.0).then(|| {
            format!(
                "{} {} {} {}",
                format_price(over, &self.currency),
                self.labels.over_your,
                format_price(self.limit, &self.currency),
                self.labels.limit_per_purchase
            )
        })
    }

    /// The meter's scale and its parts as shares: inside the limit, the overrun's end, the limit's tick.
    #[must_use]
    pub fn meter_shares(&self) -> (f64, f64, f64) {
        let scale = self.amount.max(self.limit).max(f64::MIN_POSITIVE) * 1.05;
        let inside = self.amount.min(self.limit) / scale;
        (
            inside.clamp(0.0, 1.0),
            (self.amount / scale).clamp(0.0, 1.0),
            (self.limit / scale).clamp(0.0, 1.0),
        )
    }
}

/// `m:ss` of `secs`.
fn countdown(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[derive(Clone, Copy)]
struct Request {
    c: ChatcnHandle,
    data: Computed<SpendApprovalProps>,
    latest: Latest<SpendApprovalProps>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    declined: Signal<bool>,
    expired: Signal<bool>,
    raise: Signal<bool>,
    /// When it lapses, on `clock::current_time`.
    deadline: Signal<Option<Duration>>,
    now: Signal<Duration>,
    press: OnePress,
}

impl Request {
    fn status(self) -> SpendStatus {
        if let Some(s) = self.data.with(|p| p.status) {
            // An unanswered approval holds the buttons whatever the controlled status says.
            if matches!(self.pending.get(), Pending::Busy(_)) && s == SpendStatus::Pending {
                return SpendStatus::Approving;
            }
            return s;
        }
        match self.pending.get() {
            Pending::Busy(_) => SpendStatus::Approving,
            Pending::Done(_) => SpendStatus::Approved,
            Pending::Failed(_) => SpendStatus::Error,
            Pending::Idle if self.declined.get() => SpendStatus::Declined,
            Pending::Idle if self.expired.get() => SpendStatus::Expired,
            Pending::Idle => SpendStatus::Pending,
        }
    }

    fn open(self) -> bool {
        matches!(self.status(), SpendStatus::Pending | SpendStatus::Error)
    }

    /// Lapsed by the deadline, judged now, not by whether the timer has run.
    fn lapsed_now(self) -> bool {
        self.deadline
            .get_untracked()
            .is_some_and(|d| clock::current_time() >= d)
    }

    fn approve(self) {
        if !gui::untrack(|| self.open()) || self.lapsed_now() {
            if self.lapsed_now() {
                self.expire();
            }
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_approve.clone()) else {
            return;
        };
        let decision = SpendDecision {
            raise_limit: self.raise.get_untracked() && self.latest.now(|p| p.suggested_limit.is_some()),
        };
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((decision, reply));
        });
    }

    fn decline(self) {
        if !gui::untrack(|| self.open()) {
            return;
        }
        if self.latest.now(|p| p.status.is_none()) {
            self.pending.set(Pending::Idle);
            self.declined.set(true);
        }
        if let Some(cb) = self.latest.now(|p| p.on_decline.clone()) {
            let _ = cb.call(());
        }
    }

    fn expire(self) {
        if self.expired.get_untracked() || !gui::untrack(|| self.open()) {
            return;
        }
        self.expired.set(true);
        if self.latest.now(|p| p.status.is_none()) {
            self.pending.set(Pending::Idle);
        }
        if let Some(cb) = self.latest.now(|p| p.on_expire.clone()) {
            let _ = cb.call(());
        }
    }

    fn left(self) -> Option<u64> {
        let d = self.deadline.get()?;
        let now = self.now.get();
        Some(d.saturating_sub(now).as_secs())
    }
}

/// A spend approval card showing `props` (a value, or a closure).
pub fn spend_approval<M>(props: impl IntoValue<SpendApprovalProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        // The first deadline is known before the ticker starts, so the ticker starts with it: a watch made in
        // setup takes its first value after setup and would never see the change from none to some.
        let deadline: Signal<Option<Duration>> = Signal::new(
            gui::untrack(|| data.with(|p| p.expires_in))
                .map(|s| clock::current_time().saturating_add(Duration::from_secs(s))),
        );
        let open = Signal::new(true);
        let now = use_now(Duration::from_secs(1), move || open.get() && deadline.get().is_some());
        let k = Request {
            c,
            data,
            latest,
            pending,
            attempts: Signal::new(0),
            declined: Signal::new(false),
            expired: Signal::new(false),
            raise: Signal::new(false),
            deadline,
            now,
            press: OnePress::new(move || pending.get()),
        };
        release_on_change(move || data.with(|p| p.status), pending);
        gui::watch(move || k.open(), move |o: &bool, _| open.set(*o));
        // The deadline starts when an expiry is given (again when it changes); one timer lapses it.
        let timer = Timer::scoped();
        let arm = move |secs: Option<u64>| {
            timer.stop();
            match secs {
                Some(s) => {
                    let at = clock::current_time().saturating_add(Duration::from_secs(s));
                    deadline.set(Some(at));
                    timer.start(Duration::from_secs(s), move || k.expire());
                }
                None => deadline.set(None),
            }
        };
        let arm2 = arm.clone();
        arm(gui::untrack(|| data.with(|p| p.expires_in)));
        gui::watch(move || data.with(|p| p.expires_in), move |s: &Option<u64>, _| arm2(*s));
        col(12.0)
            .named("spend-approval")
            .role(Role::Region)
            .aria_label(move || Some(data.with(SpendApprovalProps::request_words)))
            .width(pct(100.0))
            .max_width(460.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(head(k))
            .child(item(k))
            .child(limit_meter(k))
            .child(show(move || data.with(|p| p.reason.is_some()), move || reason(k)))
            .child(show(
                move || data.with(|p| p.suggested_limit.is_some()) && k.open(),
                move || raise(k),
            ))
            .child(footer(k))
    })
    .into_element()
}

fn head(k: Request) -> Div {
    let Request { c, data, .. } = k;
    row(10.0)
        .align_items(Align::Start)
        .justify_content(Justify::Between)
        .child(
            row(8.0)
                .align_items(Align::Start)
                .child(
                    icon(Icon::ShieldAlert)
                        .size(15.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.amber.fg),
                )
                .child(
                    col(2.0)
                        .child(
                            text_bound(move || data.with(SpendApprovalProps::request_words))
                                .named("spend-approval-request")
                                .role(Role::Heading)
                                .aria_level(3)
                                .font_weight(500),
                        )
                        .child(show(
                            move || data.with(|p| p.over_words().is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.over_words().unwrap_or_default()))
                                    .named("spend-approval-over")
                                    .text_size(12.0)
                                    .text_color(move || c.get().status.amber.fg)
                            },
                        )),
                ),
        )
        .child(show(
            move || k.deadline.get().is_some() && k.open(),
            move || {
                row(4.0)
                    .named("spend-approval-countdown")
                    .role(Role::Timer)
                    .aria_label(move || {
                        Some(data.with(|p| format!("{} {}", p.labels.expires_in, countdown(k.left().unwrap_or(0)))))
                    })
                    .flex_shrink(0.0)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted)
                    .child(icon(Icon::Clock).size(12.0).aria_hidden(true))
                    .child(text_bound(move || countdown(k.left().unwrap_or(0))).aria_hidden(true))
            },
        ))
}

fn item(k: Request) -> Div {
    let Request { c, data, .. } = k;
    row(12.0)
        .named("spend-approval-item")
        .child(
            div()
                .aria_hidden(true)
                .size(44.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(dynamic_view(
                    move || Pic(data.with(|p| p.item.image.clone())),
                    |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone()).size(44.0).into_element(),
                        None => div().into_element(),
                    },
                )),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(text_bound(move || data.with(|p| p.item.title.clone())).line_clamp(1))
                .child(
                    text_bound(move || {
                        data.with(|p| match &p.item.detail {
                            Some(d) => format!("{} \u{b7} {d}", p.item.merchant),
                            None => p.item.merchant.clone(),
                        })
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(money(c, "spend-approval-amount", 15.0, move || {
            data.with(|p| (p.amount, p.currency.clone()))
        }))
}

/// The meter scaled to the request: inside the limit in gray, the overrun hatched in amber, a tick and its label
/// at the limit. Decorative: the words above carry it.
fn limit_meter(k: Request) -> Div {
    let Request { c, data, .. } = k;
    let shares = move || data.with(SpendApprovalProps::meter_shares);
    let n = super::parts::narrow;
    col(4.0)
        .named("spend-approval-meter")
        .aria_hidden(true)
        .child(
            div().position(Position::Relative).height(14.0).child(
                text_bound(move || {
                    data.with(|p| {
                        format!(
                            "{} {}",
                            p.labels.limit,
                            super::parts::format_price(p.limit, &p.currency)
                        )
                    })
                })
                .position(Position::Absolute)
                .left(move || pct(100.0 * n(shares().2)))
                .translate_x(gui::style::Calc::fraction(-0.5))
                .text_size(11.0)
                .nowrap(true)
                .text_color(move || c.get().fg_muted),
            ),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(8.0)
                .radius(999.0)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .width(move || pct(100.0 * n(shares().0)))
                        .background(move || c.get().fg_subtle),
                )
                .child(show(
                    move || data.with(|p| p.amount > p.limit),
                    move || {
                        div()
                            .named("spend-approval-overrun")
                            .position(Position::Absolute)
                            .top(0.0)
                            .bottom(0.0)
                            .left(move || pct(100.0 * n(shares().2)))
                            .width(move || pct(100.0 * n(shares().1 - shares().2)))
                            .overflow(Overflow::Hidden)
                            .background(move || c.get().status.amber.bg)
                            .child(super::parts::hatch(move || c.get().status.amber.fg))
                    },
                ))
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .width(2.0)
                        .left(move || pct(100.0 * n(shares().2)))
                        .background(move || c.get().fg),
                ),
        )
}

fn reason(k: Request) -> Div {
    let Request { c, data, .. } = k;
    col(4.0)
        .named("spend-approval-reason")
        .child(
            text_bound(move || data.with(|p| p.labels.why.clone()))
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .role(Role::Blockquote)
                .padding_left(12.0)
                .border_left(2.0)
                .border_color(move || c.get().border_strong)
                .child(text_bound(move || data.with(|p| p.reason.clone().unwrap_or_default()))),
        )
}

fn raise(k: Request) -> Div {
    let Request { c, data, raise, .. } = k;
    row(8.0)
        .named("spend-approval-raise")
        .text_color(move || c.get().fg_muted)
        .child(
            checkbox()
                .checked(move || {
                    if raise.get() {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .on_change(move |on: bool| raise.set(on))
                .class(move |d| {
                    d.named("spend-approval-raise-box").aria_label(move || {
                        Some(data.with(|p| {
                            format!(
                                "{} {}",
                                p.labels.raise_to,
                                format_price(p.suggested_limit.unwrap_or_default(), &p.currency)
                            )
                        }))
                    })
                }),
        )
        .child(
            text_bound(move || {
                data.with(|p| {
                    format!(
                        "{} {}",
                        p.labels.raise_to,
                        format_price(p.suggested_limit.unwrap_or_default(), &p.currency)
                    )
                })
            })
            .aria_hidden(true),
        )
}

fn footer(k: Request) -> Div {
    let Request { c, data, .. } = k;
    col(8.0)
        .child(show(
            move || {
                matches!(
                    k.status(),
                    SpendStatus::Pending | SpendStatus::Approving | SpendStatus::Error
                )
            },
            move || {
                let busy = move || k.status() == SpendStatus::Approving;
                row(8.0)
                    .justify_content(Justify::End)
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Default)
                            .named("spend-approval-decline")
                            .disabled(busy)
                            .on_click(move |_| k.decline())
                            .child(text_bound(move || data.with(|p| p.labels.decline.clone())))
                            .into_div(),
                    )
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Default)
                            .named("spend-approval-approve")
                            .disabled(move || busy() || data.with(|p| p.on_approve.is_none()))
                            .aria_label(move || {
                                Some(data.with(|p| {
                                    if busy() {
                                        p.labels.approving.clone()
                                    } else {
                                        format!("{} {}", p.labels.approve, format_price(p.amount, &p.currency))
                                    }
                                }))
                            })
                            .on_click(move |_| k.approve())
                            .child(show(busy, || shadcn::spinner().size(14.0)))
                            .child(text_bound(move || {
                                data.with(|p| {
                                    if busy() {
                                        p.labels.approving.clone()
                                    } else {
                                        format!("{} {}", p.labels.approve, format_price(p.amount, &p.currency))
                                    }
                                })
                            }))
                            .into_div(),
                    )
            },
        ))
        .child(show(
            move || k.status() == SpendStatus::Error,
            move || {
                error_line(c, "spend-approval-error", move || match k.pending.get() {
                    Pending::Failed(m) if !m.is_empty() => m,
                    _ => data.with(|p| p.labels.failed.clone()),
                })
            },
        ))
        .child(dynamic_view(
            move || k.status(),
            move |s: &SpendStatus| {
                let s = *s;
                let words = move || {
                    data.with(|p| match s {
                        SpendStatus::Approved => p.labels.approved.clone(),
                        SpendStatus::Declined => p.labels.declined.clone(),
                        SpendStatus::Expired => p.labels.expired.clone(),
                        _ => String::new(),
                    })
                };
                if matches!(s, SpendStatus::Approved | SpendStatus::Declined | SpendStatus::Expired) {
                    row(6.0)
                        .named("spend-approval-outcome")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_color(move || {
                            if s == SpendStatus::Approved {
                                c.get().status.green.fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .animation(rise())
                        .child(
                            icon(match s {
                                SpendStatus::Approved => Icon::Check,
                                SpendStatus::Expired => Icon::Clock,
                                _ => Icon::X,
                            })
                            .size(13.0)
                            .aria_hidden(true),
                        )
                        .child(text_bound(words))
                        .into_element()
                } else {
                    div().into_element()
                }
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_names_the_amount_and_the_overrun() {
        let p = SpendApprovalProps::new(SpendItem::new("Tarn 22 L daypack", "Northfold Supply"), 128.0, 100.0)
            .agent(Some("Shopping agent".to_owned()));
        assert_eq!(p.request_words(), "Shopping agent asks to spend $128.00");
        assert_eq!(
            p.over_words().as_deref(),
            Some("$28.00 over your $100.00 limit per purchase")
        );
        let (inside, end, tick) = p.meter_shares();
        assert!(inside < end && (inside - tick).abs() < 1e-9);
        assert_eq!(countdown(293), "4:53");
        let under = SpendApprovalProps::new(SpendItem::default(), 80.0, 100.0);
        assert_eq!(under.over_words(), None);
    }
}
