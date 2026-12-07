//! Invoice-table.
use super::parts::{action, button_label, card, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use crate::evals::scores_parts::OnePress;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
/// Where an invoice stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InvoiceStatus {
    /// Paid.
    #[default]
    Paid,
    /// Open, not yet due.
    Due,
    /// Past its due date.
    PastDue,
    /// Paid back.
    Refunded,
    /// Canceled.
    Void,
}
/// One invoice.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct Invoice {
    /// Its stable id.
    pub id: String,
    /// Its number, as printed.
    pub number: String,
    /// When it was issued, as written.
    pub date: String,
    /// The period it bills, as written.
    pub period: Option<String>,
    /// Its total.
    pub amount: f64,
    /// Where it stands.
    pub status: InvoiceStatus,
    /// The address of its PDF.
    pub pdf_href: Option<String>,
}

impl Invoice {
    setters!(id: String, number: String, date: String, period: Option<String>, amount: f64, status: InvoiceStatus, pdf_href: Option<String>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InvoiceTableLabels {
    /// The table's heading.
    pub title: String,
    /// The word after the amount owed.
    pub owed: String,
    /// What the table says with no invoices.
    pub empty: String,
    /// What it says while loading.
    pub loading: String,
    /// The paid status.
    pub paid: String,
    /// The due status.
    pub due: String,
    /// The past-due status.
    pub past_due: String,
    /// The refunded status.
    pub refunded: String,
    /// The void status.
    pub void: String,
}
impl Default for InvoiceTableLabels {
    fn default() -> Self {
        Self {
            title: "Invoices".into(),
            owed: "owed".into(),
            empty: "No invoices".into(),
            loading: "Loading invoices".into(),
            paid: "Paid".into(),
            due: "Due".into(),
            past_due: "Past due".into(),
            refunded: "Refunded".into(),
            void: "Void".into(),
        }
    }
}
impl InvoiceTableLabels {
    setters!(title: String, owed: String, empty: String, loading: String, paid: String, due: String, past_due: String, refunded: String, void: String);
}
/// Options and live data for invoice-table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InvoiceTableProps {
    /// The invoices.
    pub invoices: Vec<Invoice>,
    /// The currency's code.
    pub currency: String,
    /// The locale amounts are written in.
    pub locale: String,
    /// Whether the invoices are still loading.
    pub loading: bool,
    /// What went wrong loading them.
    pub error: Option<String>,
    /// Its words.
    pub labels: InvoiceTableLabels,
    /// Called with the id of an invoice to pay.
    pub on_pay: Option<gui::Callback<String>>,
    /// Load the invoices again.
    pub on_retry: Option<gui::Callback<()>>,
    /// Called with the id of an invoice to download.
    pub on_download: Option<gui::Callback<String>>,
}
impl Default for InvoiceTableProps {
    fn default() -> Self {
        Self {
            invoices: Default::default(),
            currency: "USD".into(),
            locale: Default::default(),
            loading: Default::default(),
            error: Default::default(),
            labels: Default::default(),
            on_pay: Default::default(),
            on_retry: Default::default(),
            on_download: Default::default(),
        }
    }
}
impl InvoiceTableProps {
    setters!(invoices: Vec<Invoice>, currency: String, locale: String, loading: bool, error: Option<String>, labels: InvoiceTableLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_pay(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_pay = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_download(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_download = Some(gui::Callback::new(f));
        self
    }
}
/// Build the invoice-table.
pub fn invoice_table<M>(props: impl IntoValue<InvoiceTableProps, M>) -> Element {
    let props: Value<InvoiceTableProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let only_due = Signal::new(false);
        let amount_first = Signal::new(false);
        let rows = Computed::new(move || {
            data.with(|p| {
                let mut rows = p
                    .invoices
                    .iter()
                    .filter(|i| !only_due.get() || i.status.owed())
                    .cloned()
                    .collect::<Vec<_>>();
                if amount_first.get() {
                    rows.sort_by(|a, b| b.amount.total_cmp(&a.amount));
                } else {
                    rows.sort_by(|a, b| b.date.cmp(&a.date));
                }
                rows
            })
        });
        let c = crate::use_chatcn();
        card("invoice-table")
            .child(heading(move || {
                data.with(|p| {
                    let owed = p.invoices.iter().filter(|i| i.status.owed()).map(|i| i.amount).sum();
                    format!(
                        "{} · {} {}",
                        p.labels.title,
                        crate::generative_ui::parts::format_money_exact(owed, &p.currency),
                        p.labels.owed
                    )
                })
            }))
            .child(show(
                move || data.with(|p| p.loading || p.error.is_some()),
                move || {
                    col(6.0)
                        .role(Role::Status)
                        .child(quiet(c, move || {
                            data.with(|p| p.error.clone().unwrap_or_else(|| p.labels.loading.clone()))
                        }))
                        .child(show(
                            move || data.with(|p| p.error.is_some() && p.on_retry.is_some()),
                            move || {
                                action("invoice-table-retry", "Retry", move || {
                                    if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                        f.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| !p.loading && p.error.is_none()),
                move || {
                    col(8.0)
                        .child(
                            row(8.0)
                                .child(action("invoice-table-date", "Sort by date", move || {
                                    amount_first.set(false)
                                }))
                                .child(action("invoice-table-amount", "Sort by amount", move || {
                                    amount_first.set(true)
                                }))
                                .child(
                                    button_label("invoice-table-filter", move || {
                                        if only_due.get() {
                                            "Show all".into()
                                        } else {
                                            "Unpaid only".into()
                                        }
                                    })
                                    .on_click(move |_| only_due.set(!only_due.get_untracked())),
                                ),
                        )
                        .child(show(
                            move || rows.with(Vec::is_empty),
                            move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
                        ))
                        .child(windowed(
                            44.0,
                            360.0,
                            rows,
                            |i| i.id.clone(),
                            move |i| {
                                let guard = OnePress::new(move || i.with(|v| (v.id.clone(), v.status)));
                                row(9.0)
                                    .child(heading(move || i.with(|i| i.number.clone())))
                                    .child(quiet(c, move || {
                                        i.with(|i| {
                                            i.period
                                                .as_ref()
                                                .map_or_else(|| i.date.clone(), |p| format!("{} · {p}", i.date))
                                        })
                                    }))
                                    .child(quiet(c, move || {
                                        data.with(|p| {
                                            i.with(|i| {
                                                format!(
                                                    "{} · {}",
                                                    crate::generative_ui::parts::format_money_exact(
                                                        i.amount,
                                                        &p.currency
                                                    ),
                                                    p.labels.status(i.status)
                                                )
                                            })
                                        })
                                    }))
                                    .child(show(
                                        move || i.with(|i| i.status.owed()) && data.with(|p| p.on_pay.is_some()),
                                        move || {
                                            action("invoice-table-pay", "Pay", move || {
                                                if let Some(f) = latest.now(|p| p.on_pay.clone())
                                                    && i.with_untracked(|v| v.status.owed())
                                                    && guard.take()
                                                {
                                                    f.call(i.with_untracked(|i| i.id.clone()));
                                                }
                                            })
                                        },
                                    ))
                                    .child(show(
                                        move || {
                                            i.with(|i| i.pdf_href.is_some()) && data.with(|p| p.on_download.is_some())
                                        },
                                        move || {
                                            action("invoice-table-download", "PDF", move || {
                                                if let Some(f) = latest.now(|p| p.on_download.clone())
                                                    && let Some(url) = i.with_untracked(|i| i.pdf_href.clone())
                                                {
                                                    f.call(url);
                                                }
                                            })
                                            .role(Role::Link)
                                            .aria_label(move || Some(i.with(|i| format!("Download {}", i.number))))
                                        },
                                    ))
                            },
                        ))
                },
            ))
    })
    .into_element()
}

impl InvoiceStatus {
    fn owed(self) -> bool {
        matches!(self, Self::Due | Self::PastDue)
    }
}
impl InvoiceTableLabels {
    fn status(&self, s: InvoiceStatus) -> &str {
        match s {
            InvoiceStatus::Paid => &self.paid,
            InvoiceStatus::Due => &self.due,
            InvoiceStatus::PastDue => &self.past_due,
            InvoiceStatus::Refunded => &self.refunded,
            InvoiceStatus::Void => &self.void,
        }
    }
}
