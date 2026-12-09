//! Credit spend interaction.

use super::context_pour::{meter, share};
use super::run_check::{column, note, phase};
use super::send_morph::{flight_layer, valid_bounds};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Signal, div};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CreditSpendProps {
    /// balance setting.
    pub balance: u64,
    /// allowance setting.
    pub allowance: u64,
    /// label setting.
    pub label: String,
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// target setting.
    pub target: Option<gui::Bounds>,
}
impl Default for CreditSpendProps {
    fn default() -> Self {
        Self {
            balance: Default::default(),
            allowance: Default::default(),
            label: "Credits".into(),
            from: Default::default(),
            target: Default::default(),
        }
    }
}
impl CreditSpendProps {
    setters!(balance: u64, allowance: u64, label: String, from: Option<gui::Bounds>, target: Option<gui::Bounds>);
}

/// Build the credit spend.
pub fn credit_spend<M>(props: impl IntoValue<CreditSpendProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let balance = move || p.with(|p| p.balance);
        let old = Signal::new(0_u64);
        let _before = gui::watch(balance, move |_, prior| old.set(*prior));
        let (at, tick) = phase(balance, Duration::from_millis(620), |prior, next| next < prior);
        let allowance = move || p.with(|p| p.allowance);
        let ratio = move || share(balance(), allowance());
        let from = move || {
            p.with(|p| p.from.zip(p.target))
                .filter(|(a, b)| valid_bounds(*a) && valid_bounds(*b))
        };
        let label = move || p.with(|p| p.label.clone());
        let words = move || {
            p.with(|p| {
                if p.allowance == 0 {
                    format!("{} credits · allowance unavailable", p.balance)
                } else {
                    format!("{} of {} credits", p.balance, p.allowance)
                }
            })
        };
        let animated = move || {
            let b = balance();
            if crate::motion::reduced() {
                return b;
            }
            at.get().map_or(b, |start| {
                let left = 620_u128.saturating_sub(tick.get().saturating_sub(start).as_millis());
                let difference = u128::from(old.get().saturating_sub(b));
                b.saturating_add(u64::try_from(difference * left / 620).unwrap_or(u64::MAX))
            })
        };
        column()
            .named("credit-spend")
            .position(Position::Relative)
            .child(note(move || format!("{} · {}", label(), animated())))
            .child(meter(
                label,
                words,
                ratio,
                move || share(animated(), allowance()).unwrap_or_default(),
                move || {
                    if ratio().is_some_and(|r| r < 0.1) {
                        c.get().status.amber.fg
                    } else {
                        c.get().accent
                    }
                },
            ))
            .child(show(
                move || at.get().is_some() && from().is_some() && !crate::motion::reduced(),
                move || {
                    gui::component::dynamic_view(
                        move || at.get(),
                        move |_| {
                            gui::untrack(from).map_or_else(div, |(a, b)| {
                                flight_layer(
                                    a,
                                    b,
                                    620,
                                    move || format!("{} credits", old.get().saturating_sub(balance())),
                                    false,
                                )
                            })
                        },
                    )
                },
            ))
            .into_element()
    })
    .into_element()
}
