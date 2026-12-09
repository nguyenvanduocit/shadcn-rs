use crate::billing::{
    CreditBalanceProps, CreditPack, CreditPurchase, CreditSpend, CreditTopUpProps, credit_balance, credit_top_up,
};
use gui::prelude::*;
use gui::{Callback, Element, Signal};

use super::parts::{OnePress, action, row};

/// Ledger for this component.
#[derive(Clone, Copy)]
pub(super) struct Ledger {
    /// The balance for this record.
    pub(super) balance: Signal<f64>,
    /// The spend for this record.
    pub(super) spend: Signal<Vec<CreditSpend>>,
}
impl Ledger {
    /// Provide new handling for ledger.
    pub(super) fn new(balance: f64, spend: Vec<CreditSpend>) -> Self {
        Self {
            balance: Signal::new(if balance.is_finite() { balance.max(0.0) } else { 0.0 }),
            spend: Signal::new(spend),
        }
    }
    /// Provide charge handling for ledger.
    pub(super) fn charge(self, id: &str, action: &str, cost: f64) -> bool {
        let balance = self.balance.get_untracked();
        if !cost.is_finite() || cost < 0.0 || cost > balance {
            return false;
        }
        self.balance.set(balance - cost);
        self.record(id, action, cost);
        true
    }
    /// Provide credit handling for ledger.
    pub(super) fn credit(self, id: &str, action: &str, amount: f64) {
        let total = self.balance.get_untracked() + amount;
        if amount.is_finite() && amount >= 0.0 && total.is_finite() {
            self.balance.set(total);
            self.record(id, action, -amount);
        }
    }
    fn record(self, id: &str, action: &str, cost: f64) {
        let now = gui::clock::wall_time()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.spend.update(|rows| {
            rows.insert(
                0,
                CreditSpend {
                    id: format!("{id}-{action}-{now}-{}", rows.len()),
                    action: action.into(),
                    credits: cost,
                    at: now.to_string(),
                    detail: String::new(),
                },
            )
        });
    }
}
/// Provide credit controls handling for ledger.
pub(super) fn credit_controls(
    ledger: Ledger,
    unit: &'static str,
    open: Signal<bool>,
    packs: impl Fn() -> Vec<CreditPack> + Copy + 'static,
) -> gui::Div {
    row(5.0)
        .child(credit_balance(
            CreditBalanceProps::default()
                .balance(move || ledger.balance.get())
                .spend(move || ledger.spend.get())
                .unit(unit)
                .on_top_up(move || open.set(true)),
        ))
        .child(action("template-open-credits", "Buy credits", move || open.set(true)))
        .child(purchase_dialog(ledger, unit, open, packs, None))
}
/// Provide purchase dialog handling for ledger.
pub(super) fn purchase_dialog(
    ledger: Ledger,
    unit: &'static str,
    open: Signal<bool>,
    packs: impl Fn() -> Vec<CreditPack> + Copy + 'static,
    purchase: Option<Callback<CreditPurchase, f64>>,
) -> Element {
    let guard = OnePress::new(move || open.get());
    crate::primitives::dialog::dialog(crate::primitives::dialog::DialogSize::Lg, "Add credits", move |panel| {
        panel.child(credit_top_up(
            CreditTopUpProps::default()
                .packs(packs)
                .unit(unit)
                .balance(move || ledger.balance.get())
                .on_purchase(move |request| {
                    if !open.get_untracked() || !guard.take() {
                        return;
                    }
                    let amount = purchase
                        .as_ref()
                        .and_then(|f| f.call(request.clone()))
                        .unwrap_or_else(|| f64::from(request.credits));
                    ledger.credit("purchase", "Top up", amount);
                    open.set(false);
                }),
        ))
    })
    .open(open)
    .into_element()
}
