//! Coupon pricing interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row, toggled};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// Monthly cost at each billing cadence.
pub struct CouponPrice {
    /// Monthly billing.
    pub monthly: u32,
    /// Yearly billing expressed per month.
    pub yearly: u32,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// Billing detail below the price.
pub struct CouponBilled {
    /// Monthly billing copy.
    pub monthly: String,
    /// Yearly billing copy.
    pub yearly: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// Discount ticket.
pub struct CouponOffer {
    /// How much the discount gives.
    pub title: String,
    /// Additional conditions.
    pub detail: Option<String>,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CouponPricingProps {
    /// plan setting.
    pub plan: String,
    /// tagline setting.
    pub tagline: String,
    /// price setting.
    pub price: CouponPrice,
    /// coupon setting.
    pub coupon: Option<CouponOffer>,
    /// billed setting.
    pub billed: CouponBilled,
    /// features setting.
    pub features: Vec<String>,
    /// cta setting.
    pub cta: String,
    /// on cta setting.
    pub on_cta: Option<gui::Callback<()>>,
    /// yearly setting.
    pub yearly: Option<bool>,
    /// default yearly setting.
    pub default_yearly: bool,
    /// on yearly change setting.
    pub on_yearly_change: Option<gui::Callback<bool>>,
    /// currency mark setting.
    pub currency_mark: String,
}
impl Default for CouponPricingProps {
    fn default() -> Self {
        Self {
            plan: "Pro".into(),
            tagline: "".into(),
            price: Default::default(),
            coupon: Default::default(),
            billed: Default::default(),
            features: Default::default(),
            cta: "".into(),
            on_cta: None,
            yearly: Default::default(),
            default_yearly: Default::default(),
            on_yearly_change: None,
            currency_mark: "$".into(),
        }
    }
}
impl CouponPricingProps {
    setters!(plan: String, tagline: String, price: CouponPrice, coupon: Option<CouponOffer>, billed: CouponBilled, features: Vec<String>, cta: String, yearly: Option<bool>, default_yearly: bool, currency_mark: String);
    /// Install the on cta callback.
    #[must_use]
    pub fn on_cta(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cta = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on yearly change callback.
    #[must_use]
    pub fn on_yearly_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_yearly_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the coupon pricing.
pub fn coupon_pricing<M>(props: impl IntoValue<CouponPricingProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(gui::untrack(move || p.with(|p| p.default_yearly)));
        let yearly = move || p.with(|p| p.yearly).unwrap_or_else(|| local.get());
        let pick = move |next| {
            if next == yearly() {
                return;
            }
            let (controlled, change) = source.now(|p| (p.yearly.is_some(), p.on_yearly_change.clone()));
            if !controlled {
                local.set(next);
            }
            if let Some(f) = change {
                let _ = f.call(next);
            }
        };
        let price = move || p.with(|p| if yearly() { p.price.yearly } else { p.price.monthly });
        let old = Signal::new(0_u32);
        let _prices = gui::watch(price, move |_, previous| old.set(*previous));
        let (at, tick) = super::run_check::phase(yearly, Duration::from_millis(980), |_, _| true);
        let t = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                (tick.get().saturating_sub(t).as_secs_f32() / 0.98).clamp(0.0, 1.0)
            })
        };
        let visible_price = move || {
            if t() >= 1.0 {
                return price().to_string();
            }
            let previous = f64::from(old.get());
            let current = f64::from(price());
            let ease = f64::from(crate::motion::EASE_OUT.at(t()));
            format!("{:.0}", previous + (current - previous) * ease)
        };
        let available = move || p.with(|p| p.yearly.is_none() || p.on_yearly_change.is_some());
        let cta_guard = crate::evals::scores_parts::OnePress::new(yearly);
        column()
            .named("coupon-pricing")
            .padding(14.0)
            .position(Position::Relative)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .child(
                row()
                    .child(
                        text_bound(move || p.with(|p| p.plan.clone()))
                            .font_weight(650)
                            .flex_grow(1.0),
                    )
                    .child(
                        button("coupon-pricing-monthly", || "Monthly".into(), move || pick(false))
                            .aria_pressed(move || toggled(!yearly()))
                            .unavailable(move || !available()),
                    )
                    .child(
                        button("coupon-pricing-yearly", || "Yearly".into(), move || pick(true))
                            .aria_pressed(move || toggled(yearly()))
                            .unavailable(move || !available()),
                    ),
            )
            .child(note(move || p.with(|p| p.tagline.clone())))
            .child(
                row()
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .aria_label(move || format!("{} per month", price()))
                    .child(
                        text_bound(move || format!("{}{}", p.with(|p| p.currency_mark.clone()), visible_price()))
                            .aria_hidden(true)
                            .font_weight(650)
                            .font_family(c.mono())
                            .text_size(30.0),
                    )
                    .child(note(|| "per month".into()).aria_hidden(true)),
            )
            .child(note(move || {
                p.with(|p| {
                    if yearly() {
                        p.billed.yearly.clone()
                    } else {
                        p.billed.monthly.clone()
                    }
                })
            }))
            .child(show(
                move || p.with(|p| p.coupon.is_some()),
                move || {
                    column()
                        .named("coupon-pricing-ticket")
                        .padding(7.0)
                        .gap(2.0)
                        .border(1.0)
                        .border_color(move || c.get().status.amber.border)
                        .radius(move || c.get().radius.md)
                        .align_self(Align::End)
                        .background(move || {
                            if yearly() {
                                c.get().status.amber.bg
                            } else {
                                c.get().inset
                            }
                        })
                        .translate_y(move || {
                            gui::style::Calc::px(if yearly() {
                                -16.0 * (1.0 - t())
                            } else {
                                12.0 * (1.0 - t())
                            })
                        })
                        .rotate(move || {
                            if yearly() {
                                -3.0 * (1.0 - t()) + 2.0 * t()
                            } else {
                                3.0 * (1.0 - t())
                            }
                        })
                        .child(
                            text_bound(move || {
                                p.with(|p| p.coupon.as_ref().map_or_else(String::new, |x| x.title.clone()))
                            })
                            .font_weight(650),
                        )
                        .child(note(move || {
                            p.with(|p| p.coupon.as_ref().and_then(|x| x.detail.clone()).unwrap_or_default())
                        }))
                },
            ))
            .child(
                crate::commerce::parts::windowed(
                    26.0,
                    156.0,
                    Computed::new(move || {
                        p.with(|p| p.features.iter().enumerate().map(|(i, x)| (i, x.clone())).collect())
                    }),
                    |x| x.0.to_string(),
                    move |item| {
                        row()
                            .role(Role::ListItem)
                            .child(icon_mark(Icon::Check, 13.0).text_color(move || c.get().status.green.fg))
                            .child(note(move || item.with(|(_, x)| x.clone())))
                    },
                )
                .role(Role::List),
            )
            .child(show(
                move || p.with(|p| !p.cta.is_empty()),
                move || {
                    button(
                        "coupon-pricing-cta",
                        move || p.with(|p| p.cta.clone()),
                        move || {
                            if let Some(f) = source.now(|p| p.on_cta.clone()) {
                                cta_guard.run(|| {
                                    let _ = f.call(());
                                });
                            }
                        },
                    )
                    .unavailable(move || p.with(|p| p.on_cta.is_none()))
                },
            ))
            .into_element()
    })
    .into_element()
}
