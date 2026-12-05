//! Budget guard: a spend cap with its pace and what happens at the cap. The pace is spend per day so far; the
//! marker on the bar is where spend would be at an even pace. Past the marker the bar turns amber and the run out
//! date is spelled out; at the cap it turns red and says whether agents are paused or keep running.
//!
//! The bar is a meter with a value text ("$1,940 of $2,800"); the forecast is a polite live region with a glyph
//! and words. Nothing moves.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Icon, Live, Role, ValueRange, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::parts::Latest;
use crate::observability::parts::{add_days, col, format_day, format_money_whole, glyph, narrow, quiet, row};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where spend stands against its cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BudgetState {
    /// The pace keeps it under the cap.
    OnPace,
    /// The pace runs out before the period ends.
    RunningHot,
    /// The cap is reached.
    AtCap,
}

/// What a budget guard shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BudgetGuardProps {
    /// Spent this period.
    pub spent: f64,
    /// The cap this period.
    pub cap: f64,
    /// Today's day of the period, from 1.
    pub day: u32,
    /// The period's length in days.
    pub days_in_period: u32,
    /// The period's first day, ISO (`2026-10-01`), for the run out date.
    pub period_start: Option<String>,
    /// The heading: "Monthly budget".
    pub title: String,
    /// The money's ISO code.
    pub currency: String,
    /// Shows Change cap.
    pub on_edit_cap: Option<Callback<()>>,
}

impl Default for BudgetGuardProps {
    fn default() -> Self {
        Self {
            spent: 0.0,
            cap: 0.0,
            day: 1,
            days_in_period: 30,
            period_start: None,
            title: "Monthly budget".to_owned(),
            currency: "USD".to_owned(),
            on_edit_cap: None,
        }
    }
}

impl BudgetGuardProps {
    setters!(
        spent: f64,
        cap: f64,
        day: u32,
        days_in_period: u32,
        period_start: Option<String>,
        title: String,
        currency: String,
    );

    /// `spent` of `cap` on `day` of `days_in_period`.
    #[must_use]
    pub fn new(spent: f64, cap: f64, day: u32, days_in_period: u32) -> Self {
        Self {
            spent,
            cap,
            day,
            days_in_period,
            ..Self::default()
        }
    }

    /// Shows Change cap, which calls `f`.
    #[must_use]
    pub fn on_edit_cap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_edit_cap = Some(Callback::new(move |()| f()));
        self
    }

    fn days(&self) -> f64 {
        f64::from(self.days_in_period.max(1))
    }

    fn today(&self) -> f64 {
        f64::from(self.day.clamp(1, self.days_in_period.max(1)))
    }

    /// Spend per day so far.
    #[must_use]
    pub fn per_day(&self) -> f64 {
        self.spent.max(0.0) / self.today()
    }

    /// Where the period ends at this pace.
    #[must_use]
    pub fn projected(&self) -> f64 {
        self.per_day() * self.days()
    }

    /// Where spend would be today at an even pace, as a share of the cap.
    #[must_use]
    pub fn pace_share(&self) -> f64 {
        (self.today() / self.days()).clamp(0.0, 1.0)
    }

    /// Where spend stands.
    #[must_use]
    pub fn state(&self) -> BudgetState {
        // A cap of zero or less leaves nothing to spend: it is reached, never forecast.
        if self.cap <= 0.0 || self.spent >= self.cap {
            BudgetState::AtCap
        } else if self.projected() > self.cap {
            BudgetState::RunningHot
        } else {
            BudgetState::OnPace
        }
    }

    /// The day of the period the cap is reached at this pace (from 1), when it is.
    #[must_use]
    pub fn run_out_day(&self) -> Option<u32> {
        let per = self.per_day();
        if per <= 0.0 || self.cap <= 0.0 {
            return None;
        }
        let day = (self.cap / per).ceil();
        (1.0..100_000.0)
            .contains(&day)
            .then(|| u32::try_from(crate::observability::parts::round_count(day)).unwrap_or(u32::MAX))
    }

    /// The forecast in words.
    #[must_use]
    pub fn forecast(&self, pause_at_cap: bool) -> String {
        match self.state() {
            BudgetState::AtCap if pause_at_cap => {
                "Cap reached. Agents are paused until the next period or a higher cap.".to_owned()
            }
            BudgetState::AtCap => "Cap reached. Agents keep running; you are alerted on every 10% over.".to_owned(),
            BudgetState::RunningHot => {
                let last = self.days_in_period.max(1);
                let day = self.run_out_day().unwrap_or(last).min(last);
                // The days of the period from the run out day on, that day included: one date, one count.
                let early = last.saturating_sub(day).saturating_add(1);
                let when = self
                    .period_start
                    .as_deref()
                    .and_then(|s| add_days(s, i64::from(day.saturating_sub(1))))
                    .map_or_else(|| format!("day {day}"), |d| format_day(&d));
                let days = if early == 1 {
                    "1 day".to_owned()
                } else {
                    format!("{early} days")
                };
                format!("At this pace the budget runs out on {when}, {days} before the period ends.")
            }
            BudgetState::OnPace => format!(
                "At this pace the budget lasts the period, {} to spare.",
                format_money_whole(self.cap - self.projected(), &self.currency)
            ),
        }
    }
}

/// A budget guard being built.
#[must_use]
pub struct BudgetGuard {
    props: Value<BudgetGuardProps>,
    pause: Bind<bool>,
}

/// A budget guard showing `props` (a value, or a closure that reads the spend).
pub fn budget_guard<M>(props: impl IntoValue<BudgetGuardProps, M>) -> BudgetGuard {
    BudgetGuard {
        props: props.into_value(),
        pause: Bind::default_value(true),
    }
}

impl BudgetGuard {
    bind_setters!(pause: bool, pause_at_cap_model, pause_at_cap, default_pause_at_cap, on_pause_at_cap_change);
}

impl IntoElement for BudgetGuard {
    fn into_element(self) -> Element {
        let Self { props, pause } = self;
        once::component(move || {
            let c = use_chatcn();
            let source = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let pause = once::use_model(pause);
            let paused = move || pause.get().unwrap_or(true);
            let state = Computed::new(move || data.with(BudgetGuardProps::state));
            let money = move |v: f64| data.with(|p| format_money_whole(v, &p.currency));
            let hot = move || match state.get() {
                BudgetState::AtCap => c.get().status.red.fg,
                BudgetState::RunningHot => c.get().status.amber.fg,
                BudgetState::OnPace => c.get().fg,
            };
            let figure_color = move || {
                if state.get() == BudgetState::AtCap {
                    c.get().status.red.fg
                } else {
                    c.get().fg
                }
            };
            col(12.0)
                .named("budget-guard")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .padding(16.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .child(
                    row(8.0)
                        .align_items(Align::Start)
                        .child(
                            col(2.0)
                                .flex_grow(1.0)
                                .child(quiet(c, move || data.with(|p| p.title.clone())))
                                .child(
                                    row(6.0)
                                        .align_items(Align::Baseline)
                                        .child(
                                            text_bound(move || money(data.with(|p| p.spent)))
                                                .named("budget-guard-spent")
                                                .text_size(24.0)
                                                .font_weight(600)
                                                .tabular_nums(true)
                                                .text_color(figure_color),
                                        )
                                        .child(quiet(c, move || format!("of {}", money(data.with(|p| p.cap))))),
                                ),
                        )
                        .child(show(
                            move || data.with(|p| p.on_edit_cap.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("budget-guard-edit")
                                    .child("Change cap")
                                    .on_click(move |_| {
                                        if let Some(f) = source.now(|p| p.on_edit_cap.clone()) {
                                            let _ = f.call(());
                                        }
                                    })
                            },
                        )),
                )
                .child(meter(c, data, hot))
                .child(
                    row(6.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .tabular_nums(true)
                        .child(text_bound(move || {
                            data.with(|p| {
                                format!(
                                    "Day {} of {}, {} a day",
                                    p.day.clamp(1, p.days_in_period.max(1)),
                                    p.days_in_period.max(1),
                                    format_money_whole(p.per_day(), &p.currency)
                                )
                            })
                        }))
                        .child(div().flex_grow(1.0))
                        .child(
                            text_bound(move || {
                                format!("On pace for {}", money(data.with(BudgetGuardProps::projected)))
                            })
                            .named("budget-guard-projected"),
                        ),
                )
                .child(
                    row(8.0)
                        .named("budget-guard-forecast")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(data.with(|p| p.forecast(paused()))))
                        .align_items(Align::Start)
                        .child(show(
                            move || state.get() != BudgetState::OnPace,
                            move || glyph(Icon::CircleAlert, 14.0).margin_top(2.0).text_color(hot),
                        ))
                        .child(
                            text_bound(move || data.with(|p| p.forecast(paused())))
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .text_color(move || {
                                    if state.get() == BudgetState::OnPace {
                                        c.get().fg_muted
                                    } else {
                                        c.get().fg
                                    }
                                }),
                        ),
                )
                .child(
                    row(8.0)
                        .padding_top(12.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .child(text("Pause agents at the cap").flex_grow(1.0))
                        .child(
                            shadcn::switch()
                                .checked(paused)
                                .on_change(Callback::new(move |v: bool| pause.set(v)))
                                .class(|d| d.named("budget-guard-pause").aria_label("Pause agents at the cap")),
                        ),
                )
        })
        .into_element()
    }
}

/// The bar: spend against the cap, with the even-pace marker.
fn meter(c: ChatcnHandle, data: Computed<BudgetGuardProps>, hot: impl Fn() -> gui::Color + 'static) -> gui::Div {
    let share = move || {
        data.with(|p| {
            if p.cap > 0.0 {
                (p.spent / p.cap).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
    };
    div()
        .named("budget-guard-bar")
        .role(Role::Meter)
        .aria_label("Budget used")
        .aria_value_range(move || {
            data.with(|p| {
                ValueRange::default()
                    .now(Some(p.spent))
                    .min(0.0)
                    .max(p.cap.max(0.0))
                    .text(Some(format!(
                        "{} of {}",
                        format_money_whole(p.spent, &p.currency),
                        format_money_whole(p.cap, &p.currency)
                    )))
            })
        })
        .position(Position::Relative)
        .height(6.0)
        .radius(999.0)
        .background(move || c.get().fill)
        .child(
            div()
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(0.0)
                .bottom(0.0)
                .left(0.0)
                .width(move || pct(narrow(share()) * 100.0))
                .radius(999.0)
                .background(hot),
        )
        .child(
            div()
                .named("budget-guard-pace")
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(-2.0)
                .bottom(-2.0)
                .left(move || pct(narrow(data.with(BudgetGuardProps::pace_share)) * 100.0))
                .width(1.5)
                .background(move || c.get().fg),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pace_projects_the_period_and_names_the_run_out_day() {
        let p = BudgetGuardProps::new(1_940.0, 2_800.0, 19, 31).period_start(Some("2026-10-01".to_owned()));
        assert_eq!(p.state(), BudgetState::RunningHot);
        assert_eq!(format_money_whole(p.projected(), "USD"), "$3,165");
        assert_eq!(p.run_out_day(), Some(28));
        assert_eq!(
            p.forecast(true),
            "At this pace the budget runs out on Oct 28, 4 days before the period ends."
        );
        let calm = BudgetGuardProps::new(820.0, 2_800.0, 12, 31);
        assert_eq!(calm.state(), BudgetState::OnPace);
        assert!(calm.forecast(true).ends_with("$682 to spare."));
        let over = BudgetGuardProps::new(3_060.0, 2_800.0, 27, 31);
        assert_eq!(over.state(), BudgetState::AtCap);
        assert!(over.forecast(false).contains("keep running"));
    }
}
