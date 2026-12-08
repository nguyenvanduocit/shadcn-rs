//! Currency widget for an app response.

use super::widget_skeletons::{action, card, heading, line, row};
use crate::generative_ui::parts::{grouped, minor_digits};
use gui::component::dynamic_view;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Signal, TextField};

/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CurrencyWidgetProps {
    /// rates setting.
    pub rates: std::collections::BTreeMap<String, f64>,
    /// default from setting.
    pub default_from: String,
    /// default to setting.
    pub default_to: String,
    /// default amount setting.
    pub default_amount: f64,
    /// updated at setting.
    pub updated_at: Option<std::time::SystemTime>,
    /// stale after setting.
    pub stale_after: std::time::Duration,
    /// history setting.
    pub history: Vec<f64>,
    /// fee setting.
    pub fee: Option<f64>,
    /// currencies setting.
    pub currencies: Vec<String>,
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// locale setting.
    pub locale: String,
    /// swap label setting.
    pub swap_label: String,
    /// live label setting.
    pub live_label: String,
    /// delayed label setting.
    pub delayed_label: String,
}
impl Default for CurrencyWidgetProps {
    fn default() -> Self {
        Self {
            rates: Default::default(),
            default_from: "USD".to_owned(),
            default_to: "EUR".to_owned(),
            default_amount: 1.0,
            updated_at: Default::default(),
            stale_after: std::time::Duration::from_secs(900),
            history: Default::default(),
            fee: Default::default(),
            currencies: Default::default(),
            title: "Currency conversion".to_owned(),
            meta: Default::default(),
            locale: "en".to_owned(),
            swap_label: "Swap currencies".to_owned(),
            live_label: "Live".to_owned(),
            delayed_label: "Delayed".to_owned(),
        }
    }
}
impl CurrencyWidgetProps {
    setters!(rates: std::collections::BTreeMap<String, f64>, default_from: String, default_to: String, default_amount: f64, updated_at: Option<std::time::SystemTime>, stale_after: std::time::Duration, history: Vec<f64>, fee: Option<f64>, currencies: Vec<String>, title: String, meta: Vec<String>, locale: String, swap_label: String, live_label: String, delayed_label: String);
}

/// Build the currency widget.
pub fn currency_widget<M>(props: impl IntoValue<CurrencyWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let from = Signal::new(gui::untrack(|| p.with(|p| p.default_from.clone())));
        let to = Signal::new(gui::untrack(|| p.with(|p| p.default_to.clone())));
        let amount = Signal::new(gui::untrack(|| p.with(|p| p.default_amount)));
        let orientation = move || {
            p.with(|p| {
                let a = from.get();
                let b = to.get();
                if a == p.default_from && b == p.default_to {
                    Some(false)
                } else if a == p.default_to && b == p.default_from {
                    Some(true)
                } else {
                    None
                }
            })
        };
        let decimal_comma = move || p.with(|p| crate::observability::parts::comma_locale(&p.locale));
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(1), move || {
            p.with(|p| p.updated_at.is_some())
        });
        let rate = move || {
            p.with(|p| {
                let a = *p.rates.get(&from.get())?;
                let b = *p.rates.get(&to.get())?;
                let ratio = b / a;
                (a > 0.0 && b > 0.0 && ratio.is_finite() && ratio > 0.0).then_some(ratio)
            })
        };
        let swap = move || {
            let a = from.get_untracked();
            let b = to.get_untracked();
            let Some(converted) = rate().map(|r| amount.get_untracked() * r).filter(|n| n.is_finite()) else {
                return;
            };
            amount.set(converted);
            from.set(b);
            to.set(a);
        };
        let codes = move || {
            p.with(|p| {
                let mut codes = if p.currencies.is_empty() {
                    p.rates.keys().cloned().collect::<Vec<_>>()
                } else {
                    p.currencies.clone()
                };
                codes.sort();
                codes.dedup();
                codes
            })
        };
        let side = move |right: bool| {
            let code = if right { to } else { from };
            let formatted = move || {
                let result = if right {
                    rate().map(|r| amount.get() * r)
                } else {
                    Some(amount.get())
                };
                result.map_or_else(String::new, |v| {
                    let text = grouped(v, minor_digits(&code.get()), false);
                    if decimal_comma() {
                        text.replace(',', "\u{202f}").replace('.', ",")
                    } else {
                        text
                    }
                })
            };
            let field = TextField::new(gui::untrack(formatted));
            let _watch = gui::watch(
                move || (formatted(), field.focus.is_focused()),
                move |(value, focused), _| {
                    if !focused && field.with_value(|text| text != value) {
                        field.set_text(value.clone());
                    }
                },
            );
            row()
                .child(
                    shadcn::input()
                        .named(if right {
                            "currency-widget-target"
                        } else {
                            "currency-widget-source"
                        })
                        .field(field)
                        .map(move |input| input.aria_label(move || format!("Amount in {}", code.get())))
                        .on_change(move |text: String| {
                            let text = if decimal_comma() {
                                text.replace(['\u{202f}', '\u{a0}', ' '], "").replace(',', ".")
                            } else {
                                text.replace(',', "")
                            };
                            if let Ok(n) = text.parse::<f64>()
                                && n.is_finite()
                            {
                                if !right {
                                    amount.set(n);
                                } else if let Some(value) =
                                    rate().map(|rate| n / rate).filter(|value| value.is_finite())
                                {
                                    amount.set(value);
                                }
                            }
                        }),
                )
                .child(
                    shadcn::select(
                        gui::Bind::value(move || Some(code.get())).on_change(move |value: Option<String>| {
                            if let Some(key) = value
                                && codes().contains(&key)
                            {
                                if key == (if right { from } else { to }).get_untracked() {
                                    swap();
                                } else {
                                    code.set(key);
                                }
                            }
                        }),
                        move |cx| {
                            vec![
                                cx.value("Choose currency"),
                                cx.content_layout(move |_, slots| {
                                    slots.each(codes, String::clone, |cx, slots, item| {
                                        let key = item.key();
                                        slots.push(cx.item(key.clone(), key).finish());
                                    })
                                })
                                .finish(),
                            ]
                        },
                    )
                    .width(120.0),
                )
        };
        card("currency-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .child(side(false))
            .child(action(
                "currency-widget-swap",
                move || p.with(|p| p.swap_label.clone()),
                swap,
            ))
            .child(side(true))
            .child(line(move || {
                let Some(r) = rate() else {
                    return "Rate unavailable".to_owned();
                };
                format!("1 {} = {} {}", from.get(), grouped(r, 6, true), to.get())
            }))
            .child(line(move || {
                let _ = tick.get();
                p.with(|p| {
                    p.updated_at.map_or_else(String::new, |date| {
                        if gui::clock::wall_time().duration_since(date).unwrap_or_default() >= p.stale_after {
                            p.delayed_label.clone()
                        } else {
                            p.live_label.clone()
                        }
                    })
                })
            }))
            .child(line(move || {
                p.with(|p| {
                    p.fee
                        .zip(rate())
                        .filter(|(f, _)| (0.0..=1.0).contains(f))
                        .map_or_else(String::new, |(f, r)| {
                            format!(
                                "After fee: {} {}",
                                grouped(amount.get() * r * (1.0 - f), minor_digits(&to.get()), false),
                                to.get()
                            )
                        })
                })
            }))
            .child(dynamic_view(
                move || {
                    p.with(|p| {
                        let Some(reversed) = orientation() else {
                            return Vec::new();
                        };
                        if reversed {
                            p.history
                                .iter()
                                .filter(|n| **n > 0.0 && n.is_finite())
                                .map(|n| (1.0 / n).to_bits())
                                .collect::<Vec<_>>()
                        } else {
                            p.history.iter().copied().map(f64::to_bits).collect::<Vec<_>>()
                        }
                    })
                },
                |history| {
                    (!history.is_empty()).then(|| {
                        crate::generative_ui::sparkline(&crate::generative_ui::SparklineProps::new(
                            history.iter().copied().map(f64::from_bits).collect(),
                        ))
                    })
                },
            ))
            .child(line(move || {
                p.with(|p| {
                    let Some(reversed) = orientation() else {
                        return String::new();
                    };
                    let delta = p
                        .history
                        .first()
                        .zip(p.history.last())
                        .filter(|(a, b)| **a > 0.0 && **b > 0.0 && a.is_finite() && b.is_finite());
                    delta.map_or_else(String::new, |(a, b)| {
                        let change = if reversed { a / b - 1.0 } else { b / a - 1.0 };
                        format!("History change: {:+.1}%", change * 100.0)
                    })
                })
            }))
            .into_element()
    })
    .into_element()
}
