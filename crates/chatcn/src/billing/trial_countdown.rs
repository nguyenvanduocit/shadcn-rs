//! Trial countdown.

use super::capability_card::{
    BillingLabels, BillingLocale, action, card, meter, provide_billing_text, reading, status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Role, div};
use std::rc::Rc;
/// Display style of the trial countdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrialVariant {
    /// Show the countdown in a card.
    #[default]
    Card,
    /// Show the countdown as a bar.
    Bar,
    /// Show the countdown as a chip.
    Chip,
    /// Show the countdown with a timeline.
    Timeline,
}

/// What happens when the trial ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TrialAfter {
    /// Downgrade without naming the destination plan.
    #[default]
    Downgrade,
    /// Downgrade to the named plan.
    DowngradeTo(String),
    /// Charge the displayed price.
    Charge(String),
}

/// Inputs and application actions for trial countdown.
#[non_exhaustive]
#[derive(Clone)]
pub struct TrialCountdownProps {
    labels: BillingLabels,
    locale: BillingLocale,
    plan: Value<String>,
    started_at: Value<Option<std::time::SystemTime>>,
    ends_at: Value<Option<std::time::SystemTime>>,
    after: Value<TrialAfter>,
    variant: Value<TrialVariant>,
    now: Value<Option<std::time::SystemTime>>,
    reminder_days_before: Value<Option<u32>>,
    on_upgrade: Option<Rc<dyn Fn()>>,
    on_manage: Option<Rc<dyn Fn()>>,
}

impl Default for TrialCountdownProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            plan: Value::Fixed("Pro".to_owned()),
            started_at: Value::Fixed(None),
            ends_at: Value::Fixed(None),
            after: Value::Fixed(TrialAfter::Downgrade),
            variant: Value::Fixed(TrialVariant::Card),
            now: Value::Fixed(None),
            reminder_days_before: Value::Fixed(Some(2)),
            on_upgrade: None,
            on_manage: None,
        }
    }
}

impl TrialCountdownProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the plan.
    #[must_use]
    pub fn plan<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.plan = value.into_value();
        self
    }

    /// Sets the started at.
    #[must_use]
    pub fn started_at<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.started_at = value.into_value();
        self
    }

    /// Sets the ends at.
    #[must_use]
    pub fn ends_at<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.ends_at = value.into_value();
        self
    }

    /// Sets the after.
    #[must_use]
    pub fn after<M>(mut self, value: impl IntoValue<TrialAfter, M>) -> Self {
        self.after = value.into_value();
        self
    }

    /// Sets the variant.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<TrialVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Sets the now.
    #[must_use]
    pub fn now<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.now = value.into_value();
        self
    }

    /// Sets the reminder days before.
    #[must_use]
    pub fn reminder_days_before<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.reminder_days_before = value.into_value();
        self
    }

    /// Registers the on upgrade handler.
    #[must_use]
    pub fn on_upgrade(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_upgrade = Some(Rc::new(handler));
        self
    }

    /// Registers the on manage handler.
    #[must_use]
    pub fn on_manage(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_manage = Some(Rc::new(handler));
        self
    }
}

/// Mounts trial countdown.
#[must_use]
pub fn trial_countdown(props: TrialCountdownProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let plan = Computed::new(move || crate::read(&props.plan));
        let started_at = Computed::new(move || crate::read(&props.started_at));
        let ends_at = Computed::new(move || crate::read(&props.ends_at));
        let after = Computed::new(move || crate::read(&props.after));
        let variant = Computed::new(move || crate::read(&props.variant));
        let now = Computed::new(move || crate::read(&props.now));
        let reminder_days_before = Computed::new(move || crate::read(&props.reminder_days_before));
        let on_upgrade = props.on_upgrade;
        let on_manage = props.on_manage;
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(30), move || {
            now.get().is_none() && ends_at.get().is_some()
        });
        let clock = move || {
            let _tick = tick.get();
            now.get().unwrap_or_else(gui::clock::wall_time)
        };
        let left = move || ends_at.get().map(|end| end.duration_since(clock()).unwrap_or_default());
        let days = move || {
            left().map(|time| {
                time.as_secs()
                    .saturating_add(u64::from(time.subsec_nanos() > 0))
                    .div_ceil(86_400)
            })
        };
        let fraction = move || {
            let duration = ends_at.get()?.duration_since(started_at.get()?).ok()?.as_secs_f64();
            (duration > 0.0).then(|| (1.0 - left().unwrap_or_default().as_secs_f64() / duration).clamp(0.0, 1.0))
        };
        let end_text = move || {
            let end = ends_at.get()?;
            let day = end
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs()
                .checked_div(86_400)?;
            words.date(i64::try_from(day).ok()?)
        };
        let headline = move || match days() {
            Some(0) => words.message("{0} trial ended", &[("0", plan.get())]),
            Some(days) => words.message(
                "{0} trial · {days} days left",
                &[("0", plan.get()), ("days", days.to_string())],
            ),
            None => words.message("{0} trial · end date unavailable", &[("0", plan.get())]),
        };
        let theme = crate::theme::use_chatcn();
        card("trial-countdown")
            .max_width(move || {
                if variant.get() == TrialVariant::Chip {
                    264.0
                } else {
                    520.0
                }
            })
            .padding(move || if variant.get() == TrialVariant::Chip { 8.0 } else { 16.0 })
            .child(status_line(headline).font_weight(600))
            .child(reading(move || match after.get() {
                TrialAfter::Downgrade => end_text().map_or_else(
                    || "Your trial ends without a charge".to_owned(),
                    |date| words.message("Ends on {date} without a charge", &[("date", date)]),
                ),
                TrialAfter::DowngradeTo(plan) => match end_text() {
                    Some(date) => words.message(
                        "Your plan changes to {plan} on {date}",
                        &[("plan", plan), ("date", date)],
                    ),
                    None => words.message("Your plan changes to {plan} when the trial ends", &[("plan", plan)]),
                },
                TrialAfter::Charge(price) => match end_text() {
                    Some(date) => words.message(
                        "You will be charged {price} on {date}",
                        &[("price", price), ("date", date)],
                    ),
                    None => words.message("You will be charged {price} when the trial ends", &[("price", price)]),
                },
            }))
            .child(show(
                move || variant.get() == TrialVariant::Card && fraction().is_some(),
                move || meter(fraction).aria_hidden(true),
            ))
            .child(show(
                move || variant.get() == TrialVariant::Timeline && fraction().is_some(),
                move || {
                    use crate::observability::parts::{Mark, Sketch, sketch};
                    div()
                        .role(Role::Image)
                        .aria_label(move || Some(headline()))
                        .child(
                            sketch(move || {
                                let filled = crate::generative_ui::parts::narrow(fraction().unwrap_or_default());
                                let tokens = theme.get();
                                let total = started_at
                                    .get()
                                    .zip(ends_at.get())
                                    .and_then(|(start, end)| end.duration_since(start).ok())
                                    .map_or(1, |duration| duration.as_secs().div_ceil(86_400).max(1));
                                let groups = u32::try_from(total.min(48)).unwrap_or(48);
                                let span = 1.0 / crate::generative_ui::parts::narrow(f64::from(groups));
                                let mut marks = (0..groups)
                                    .map(|index| {
                                        let left = crate::generative_ui::parts::narrow(f64::from(index)) * span;
                                        let right = (left + span * 0.8).min(1.0);
                                        let color = if right <= filled {
                                            tokens.primary
                                        } else if days().is_some_and(|days| days <= 2) {
                                            tokens.status.amber.bg
                                        } else {
                                            tokens.inset
                                        };
                                        Mark::Fill {
                                            pts: vec![(left, 0.2), (right, 0.2), (right, 0.85), (left, 0.85)],
                                            color,
                                        }
                                    })
                                    .collect::<Vec<_>>();
                                marks.push(Mark::Line {
                                    pts: vec![(filled, 0.0), (filled, 1.0)],
                                    color: tokens.fg,
                                    width: 1.0,
                                    dash: None,
                                });
                                Sketch { marks, relative: true }
                            })
                            .height(24.0)
                            .width(pct(100.0)),
                        )
                        .child(reading(|| "Today".to_owned()))
                },
            ))
            .child(show(
                move || variant.get() == TrialVariant::Timeline && reminder_days_before.get().is_some(),
                move || {
                    reading(move || {
                        words.message(
                            "Reminder {0} days before the trial ends",
                            &[("0", format!("{}", reminder_days_before.get().unwrap_or_default()))],
                        )
                    })
                },
            ))
            .child(
                on_upgrade
                    .is_some()
                    .then(|| action("trial-countdown-upgrade", "Upgrade", on_upgrade, || true)),
            )
            .child(
                on_manage
                    .is_some()
                    .then(|| action("trial-countdown-manage", "Manage trial", on_manage, || true)),
            )
    })
    .into_element()
}
