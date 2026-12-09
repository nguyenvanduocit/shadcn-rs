//! Budget brake interaction.

use super::context_pour::meter;
use super::run_check::{button, column, icon_mark, note, phase, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct BudgetBrakeProps {
    /// spent setting.
    pub spent: f64,
    /// budget setting.
    pub budget: f64,
    /// currency setting.
    pub currency: String,
    /// scope setting.
    pub scope: String,
    /// on raise setting.
    pub on_raise: Option<gui::Callback<()>>,
    /// raise label setting.
    pub raise_label: Option<String>,
    /// on stop setting.
    pub on_stop: Option<gui::Callback<()>>,
    /// on brake setting.
    pub on_brake: Option<gui::Callback<()>>,
}
impl Default for BudgetBrakeProps {
    fn default() -> Self {
        Self {
            spent: Default::default(),
            budget: Default::default(),
            currency: "USD".into(),
            scope: "this run".into(),
            on_raise: None,
            raise_label: Default::default(),
            on_stop: None,
            on_brake: None,
        }
    }
}
impl BudgetBrakeProps {
    setters!(spent: f64, budget: f64, currency: String, scope: String, raise_label: Option<String>);
    /// Install the on raise callback.
    #[must_use]
    pub fn on_raise(mut self, f: impl Fn() + 'static) -> Self {
        self.on_raise = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on stop callback.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on brake callback.
    #[must_use]
    pub fn on_brake(mut self, f: impl Fn() + 'static) -> Self {
        self.on_brake = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the budget brake.
pub fn budget_brake<M>(props: impl IntoValue<BudgetBrakeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let ratio = move || {
            p.with(|p| {
                if p.budget.is_finite() && p.budget > 0.0 && p.spent.is_finite() {
                    Some(crate::generative_ui::parts::narrow(p.spent.max(0.0) / p.budget))
                } else {
                    None
                }
            })
        };
        let braked =
            move || p.with(|p| p.budget.is_finite() && p.budget > 0.0 && p.spent.is_finite() && p.spent >= p.budget);
        let _brake = gui::watch(braked, move |new, _| {
            if *new {
                if let Some(f) = source.now(|p| p.on_brake.clone()) {
                    let _ = f.call(());
                }
            }
        });
        let label = move || p.with(|p| format!("Budget for {}", p.scope));
        let words = move || {
            p.with(|p| {
                if ratio().is_none() {
                    return "Budget unavailable".into();
                }
                format!(
                    "{} of {} spent",
                    crate::generative_ui::parts::format_money_exact(p.spent, &p.currency),
                    crate::generative_ui::parts::format_money_exact(p.budget, &p.currency)
                )
            })
        };
        let stop = crate::evals::scores_parts::OnePress::new(move || p.with(|p| (p.scope.clone(), braked())));
        let raise = crate::evals::scores_parts::OnePress::new(|| ());
        let (at, tick) = phase(braked, Duration::from_millis(420), |_, new| *new);
        let drop = move || {
            if crate::motion::reduced() {
                0.0
            } else {
                at.get().map_or(0.0, |at| {
                    -12.0
                        * (1.0
                            - crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.42).min(1.0)))
                })
            }
        };
        column()
            .named("budget-brake")
            .child(
                text_bound(move || {
                    if braked() {
                        "Paused at the budget".into()
                    } else {
                        label()
                    }
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(
                row()
                    .child(meter(
                        label,
                        words,
                        ratio,
                        move || ratio().unwrap_or_default(),
                        move || {
                            if braked() {
                                c.get().status.red.fg
                            } else if ratio().is_some_and(|r| r >= 0.8) {
                                c.get().status.amber.fg
                            } else {
                                c.get().accent
                            }
                        },
                    ))
                    .child(show(braked, move || {
                        div()
                            .translate_y(move || gui::style::Calc::px(drop()))
                            .child(icon_mark(Icon::Square, 15.0))
                    })),
            )
            .child(note(words))
            .child(show(braked, move || {
                row()
                    .child(show(
                        move || p.with(|p| p.on_raise.is_some()),
                        move || {
                            button(
                                "budget-brake-raise",
                                move || {
                                    p.with(|p| {
                                        p.raise_label.clone().unwrap_or_else(|| {
                                            format!(
                                                "Raise to {}",
                                                crate::generative_ui::parts::format_money_exact(
                                                    p.budget * 2.0,
                                                    &p.currency
                                                )
                                            )
                                        })
                                    })
                                },
                                move || {
                                    raise.run(|| {
                                        if braked()
                                            && let Some(f) = source.now(|p| p.on_raise.clone())
                                        {
                                            let _ = f.call(());
                                        }
                                    })
                                },
                            )
                        },
                    ))
                    .child(show(
                        move || p.with(|p| p.on_stop.is_some()),
                        move || {
                            button(
                                "budget-brake-stop",
                                || "End run".into(),
                                move || {
                                    if braked()
                                        && let Some(f) = source.now(|p| p.on_stop.clone())
                                        && stop.take()
                                    {
                                        let _ = f.call(());
                                    }
                                },
                            )
                            .unavailable(move || stop.held())
                        },
                    ))
            }))
            .into_element()
    })
    .into_element()
}
