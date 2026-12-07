//! Billing-overview.
use super::parts::{action, card, col, fraction, heading, meter, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Role};
use std::time::SystemTime;
/// Where the subscription stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BillingPlanStatus {
    /// Paid up.
    #[default]
    Active,
    /// A payment failed.
    PastDue,
    /// Canceled; it ends at the period's end.
    Canceled,
}
/// What an invoice line charges for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BillingLineKind {
    /// A fixed price (the plan, seats).
    #[default]
    Fixed,
    /// Metered usage.
    Usage,
}
/// The plan the workspace is on.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingPlan {
    /// Its name.
    pub name: String,
    /// Its price, as written.
    pub price: String,
    /// What the price is per (`seat / month`).
    pub per: String,
    /// Seats used and seats bought.
    pub seats: Option<(u32, u32)>,
    /// When it renews, as written.
    pub renews_at: Option<String>,
    /// Where it stands.
    pub status: BillingPlanStatus,
    /// The last day of grace after a failed payment, as written.
    pub grace_until: Option<String>,
}

impl BillingPlan {
    setters!(name: String, price: String, per: String, seats: Option<(u32, u32)>, renews_at: Option<String>, status: BillingPlanStatus, grace_until: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingInvoice {
    /// When it is issued, as written.
    pub date: String,
    /// Its lines.
    pub lines: Vec<BillingLine>,
}

impl BillingInvoice {
    setters!(date: String, lines: Vec<BillingLine>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingLine {
    /// What it charges for.
    pub label: String,
    /// Its amount so far.
    pub amount: f64,
    /// Fixed or metered.
    pub kind: BillingLineKind,
    /// Its amount projected to the period's end.
    pub projected: Option<f64>,
}

impl BillingLine {
    setters!(label: String, amount: f64, kind: BillingLineKind, projected: Option<f64>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingPeriod {
    /// When it began.
    pub start: SystemTime,
    /// When it ends.
    pub end: SystemTime,
}
impl Default for BillingPeriod {
    fn default() -> Self {
        Self {
            start: SystemTime::UNIX_EPOCH,
            end: SystemTime::UNIX_EPOCH,
        }
    }
}
impl BillingPeriod {
    setters!(start: SystemTime, end: SystemTime);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingUsage {
    /// What is metered.
    pub label: String,
    /// How much is used.
    pub used: f64,
    /// How much the plan includes.
    pub limit: f64,
    /// The unit the amounts are in.
    pub unit: String,
    /// What usage past the limit costs, as written.
    pub overage: Option<String>,
}

impl BillingUsage {
    setters!(label: String, used: f64, limit: f64, unit: String, overage: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingPayment {
    /// The card's brand.
    pub brand: String,
    /// The card number's last four digits.
    pub last4: String,
    /// When the card expires, as written.
    pub expires: String,
}

impl BillingPayment {
    setters!(brand: String, last4: String, expires: String);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingOverviewLabels {
    /// The past-due warning's heading.
    pub past_due: String,
    /// The next invoice's heading.
    pub invoice: String,
}
impl Default for BillingOverviewLabels {
    fn default() -> Self {
        Self {
            past_due: "Payment past due".into(),
            invoice: "Next invoice".into(),
        }
    }
}
impl BillingOverviewLabels {
    setters!(past_due: String, invoice: String);
}
/// Options and live data for billing-overview.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BillingOverviewProps {
    /// The plan.
    pub plan: BillingPlan,
    /// The next invoice.
    pub invoice: Option<BillingInvoice>,
    /// The current billing period.
    pub period: Option<BillingPeriod>,
    /// The metered usage.
    pub usage: Vec<BillingUsage>,
    /// The payment method.
    pub payment: Option<BillingPayment>,
    /// Where invoices are sent.
    pub billing_email: Option<String>,
    /// The currency's code.
    pub currency: String,
    /// The locale amounts are written in.
    pub locale: String,
    /// The time the period is judged at; none reads the clock.
    pub now: Option<SystemTime>,
    /// Its words.
    pub labels: BillingOverviewLabels,
    /// Change the plan.
    pub on_change_plan: Option<gui::Callback<()>>,
    /// Manage seats.
    pub on_manage_seats: Option<gui::Callback<()>>,
    /// Change the payment method.
    pub on_change_payment: Option<gui::Callback<()>>,
    /// Open the invoice history.
    pub on_view_invoices: Option<gui::Callback<()>>,
}
impl Default for BillingOverviewProps {
    fn default() -> Self {
        Self {
            plan: Default::default(),
            invoice: Default::default(),
            period: Default::default(),
            usage: Default::default(),
            payment: Default::default(),
            billing_email: Default::default(),
            currency: "USD".into(),
            locale: Default::default(),
            now: Default::default(),
            labels: Default::default(),
            on_change_plan: Default::default(),
            on_manage_seats: Default::default(),
            on_change_payment: Default::default(),
            on_view_invoices: Default::default(),
        }
    }
}
impl BillingOverviewProps {
    setters!(plan: BillingPlan, invoice: Option<BillingInvoice>, period: Option<BillingPeriod>, usage: Vec<BillingUsage>, payment: Option<BillingPayment>, billing_email: Option<String>, currency: String, locale: String, now: Option<SystemTime>, labels: BillingOverviewLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_change_plan(mut self, f: impl Fn() + 'static) -> Self {
        self.on_change_plan = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_manage_seats(mut self, f: impl Fn() + 'static) -> Self {
        self.on_manage_seats = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_change_payment(mut self, f: impl Fn() + 'static) -> Self {
        self.on_change_payment = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_view_invoices(mut self, f: impl Fn() + 'static) -> Self {
        self.on_view_invoices = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the billing-overview.
pub fn billing_overview<M>(props: impl IntoValue<BillingOverviewProps, M>) -> Element {
    let props: Value<BillingOverviewProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let lines = Computed::new(move || data.with(|p| p.invoice.as_ref().map_or_else(Vec::new, |i| i.lines.clone())));
        let usage = Computed::new(move || data.with(|p| p.usage.clone()));
        let money = move |v| data.with(|p| crate::generative_ui::parts::format_money_exact(v, &p.currency));
        card("billing-overview")
            .child(heading(move || {
                data.with(|p| format!("{} · {} {}", p.plan.name, p.plan.price, p.plan.per))
            }))
            .child(show(
                move || data.with(|p| p.plan.status == BillingPlanStatus::PastDue),
                move || {
                    col(4.0)
                        .role(Role::Alert)
                        .child(heading(move || data.with(|p| p.labels.past_due.clone())))
                        .child(quiet(c, move || {
                            data.with(|p| p.plan.grace_until.clone().unwrap_or_default())
                        }))
                },
            ))
            .child(quiet(c, move || {
                data.with(|p| match p.plan.status {
                    BillingPlanStatus::Canceled => "Will not renew".into(),
                    _ => p
                        .plan
                        .renews_at
                        .as_ref()
                        .map(|s| format!("Renews {s}"))
                        .unwrap_or_default(),
                })
            }))
            .child(quiet(c, move || {
                data.with(|p| {
                    p.plan
                        .seats
                        .map(|(used, total)| format!("{used} / {total} seats"))
                        .unwrap_or_default()
                })
            }))
            .child(
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.on_change_plan.is_some()),
                        move || {
                            action("billing-overview-plan", "Change plan", move || {
                                if let Some(f) = latest.now(|p| p.on_change_plan.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_manage_seats.is_some()),
                        move || {
                            action("billing-overview-seats", "Manage seats", move || {
                                if let Some(f) = latest.now(|p| p.on_manage_seats.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.invoice.is_some()),
                move || {
                    col(6.0)
                        .child(heading(move || {
                            data.with(|p| {
                                format!(
                                    "{} · {}",
                                    p.labels.invoice,
                                    p.invoice.as_ref().map(|i| i.date.as_str()).unwrap_or_default()
                                )
                            })
                        }))
                        .child(windowed(
                            28.0,
                            240.0,
                            lines,
                            |l| l.label.clone(),
                            move |l| quiet_line(c, l, money),
                        ))
                        .child(heading(move || {
                            format!("Total {}", money(lines.with(|l| l.iter().map(|l| l.amount).sum())))
                        }))
                },
            ))
            .child(windowed(
                52.0,
                240.0,
                usage,
                |u| u.label.clone(),
                move |u| {
                    col(4.0)
                        .child(heading(move || {
                            u.with(|u| format!("{} · {} / {} {}", u.label, u.used, u.limit, u.unit))
                        }))
                        .child(meter(
                            move || u.with(|u| u.label.clone()),
                            move || u.with(|u| fraction(u.used, u.limit)),
                        ))
                        .child(quiet(c, move || u.with(|u| u.overage.clone().unwrap_or_default())))
                },
            ))
            .child(quiet(c, move || {
                data.with(|p| {
                    p.payment
                        .as_ref()
                        .map(|v| format!("{} •••• {} · {}", v.brand, v.last4, v.expires))
                        .unwrap_or_default()
                })
            }))
            .child(quiet(c, move || {
                data.with(|p| p.billing_email.clone().unwrap_or_default())
            }))
            .child(
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.on_change_payment.is_some()),
                        move || {
                            action("billing-overview-payment", "Change payment", move || {
                                if let Some(f) = latest.now(|p| p.on_change_payment.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_view_invoices.is_some()),
                        move || {
                            action("billing-overview-invoices", "View invoices", move || {
                                if let Some(f) = latest.now(|p| p.on_view_invoices.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    )),
            )
    })
    .into_element()
}

fn quiet_line(c: crate::theme::ChatcnHandle, l: Computed<BillingLine>, money: impl Fn(f64) -> String + 'static) -> Div {
    row(6.0).child(quiet(c, move || {
        l.with(|l| {
            let projected = l
                .projected
                .filter(|_| l.kind == BillingLineKind::Usage)
                .map(|v| format!(" · {} projected", money(v)))
                .unwrap_or_default();
            format!("{} · {}{projected}", l.label, money(l.amount))
        })
    }))
}
