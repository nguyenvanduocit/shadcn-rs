//! Limit paywall.

use super::capability_card::{BillingLabels, BillingLocale, card, provide_billing_text, reading, status_line};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bounds, Computed, Element, Role, Signal, div};
use std::rc::Rc;
/// Visual treatment applied to the locked content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LimitTreatment {
    /// Obscure the content with dithering.
    #[default]
    Dither,
    /// Obscure the content with blur.
    Blur,
}
/// State of the paywall’s upgrade action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LimitStatus {
    /// The upgrade action is idle.
    #[default]
    Idle,
    /// The upgrade is being processed.
    Processing,
    /// The upgrade failed.
    Failed,
}
/// Plan advertised by the limit paywall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LimitPlan {
    /// Display name of the plan.
    pub name: String,
    /// Display price of the plan.
    pub price: String,
    /// Display text for the billing period.
    pub period: String,
    /// Features shown for the plan.
    pub features: Vec<String>,
}

/// Inputs and application actions for limit paywall.
#[non_exhaustive]
#[derive(Clone)]
pub struct LimitPaywallProps {
    labels: BillingLabels,
    locale: BillingLocale,
    children: Option<Element>,
    locked: Value<bool>,
    treatment: Value<LimitTreatment>,
    cell_size: Value<f64>,
    title: Value<String>,
    description: Value<String>,
    plan: Value<Option<LimitPlan>>,
    action_label: Value<String>,
    dismiss_label: Value<String>,
    default_dismissed: bool,
    resets_at: Value<Option<std::time::SystemTime>>,
    reset_what: Value<String>,
    status: Value<LimitStatus>,
    error: Value<String>,
    min_height: Value<f32>,
    on_upgrade: Option<Rc<dyn Fn()>>,
    on_dismiss: Option<Rc<dyn Fn()>>,
    on_reset: Option<Rc<dyn Fn()>>,
}

impl Default for LimitPaywallProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            children: None,
            locked: Value::Fixed(true),
            treatment: Value::Fixed(LimitTreatment::Dither),
            cell_size: Value::Fixed(3.0),
            title: Value::Fixed("You reached your limit".to_owned()),
            description: Value::Fixed("".to_owned()),
            plan: Value::Fixed(None),
            action_label: Value::Fixed("Upgrade".to_owned()),
            dismiss_label: Value::Fixed("Maybe later".to_owned()),
            default_dismissed: false,
            resets_at: Value::Fixed(None),
            reset_what: Value::Fixed("Limit resets".to_owned()),
            status: Value::Fixed(LimitStatus::Idle),
            error: Value::Fixed("Upgrade failed".to_owned()),
            min_height: Value::Fixed(320.0),
            on_upgrade: None,
            on_dismiss: None,
            on_reset: None,
        }
    }
}

impl LimitPaywallProps {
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

    /// Sets the children.
    #[must_use]
    pub fn children(mut self, value: Option<Element>) -> Self {
        self.children = value;
        self
    }

    /// Sets the locked.
    #[must_use]
    pub fn locked<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.locked = value.into_value();
        self
    }

    /// Sets the treatment.
    #[must_use]
    pub fn treatment<M>(mut self, value: impl IntoValue<LimitTreatment, M>) -> Self {
        self.treatment = value.into_value();
        self
    }

    /// Sets the cell size.
    #[must_use]
    pub fn cell_size<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.cell_size = value.into_value();
        self
    }

    /// Sets the title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets the description.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.description = value.into_value();
        self
    }

    /// Sets the plan.
    #[must_use]
    pub fn plan<M>(mut self, value: impl IntoValue<Option<LimitPlan>, M>) -> Self {
        self.plan = value.into_value();
        self
    }

    /// Sets the action label.
    #[must_use]
    pub fn action_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.action_label = value.into_value();
        self
    }

    /// Sets the dismiss label.
    #[must_use]
    pub fn dismiss_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.dismiss_label = value.into_value();
        self
    }

    /// Sets the default dismissed.
    #[must_use]
    pub fn default_dismissed(mut self, value: bool) -> Self {
        self.default_dismissed = value;
        self
    }

    /// Sets the resets at.
    #[must_use]
    pub fn resets_at<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.resets_at = value.into_value();
        self
    }

    /// Sets the reset what.
    #[must_use]
    pub fn reset_what<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.reset_what = value.into_value();
        self
    }

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<LimitStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Sets the min height.
    #[must_use]
    pub fn min_height<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.min_height = value.into_value();
        self
    }

    /// Registers the on upgrade handler.
    #[must_use]
    pub fn on_upgrade(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_upgrade = Some(Rc::new(handler));
        self
    }

    /// Registers the on dismiss handler.
    #[must_use]
    pub fn on_dismiss(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Registers the on reset handler.
    #[must_use]
    pub fn on_reset(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }
}

/// Mounts limit paywall.
#[must_use]
pub fn limit_paywall(props: LimitPaywallProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let children = props.children;
        let locked = Computed::new(move || crate::read(&props.locked));
        let treatment = Computed::new(move || crate::read(&props.treatment));
        let cell_size = Computed::new(move || crate::read(&props.cell_size));
        let title = Computed::new(move || crate::read(&props.title));
        let description = Computed::new(move || crate::read(&props.description));
        let plan = Computed::new(move || crate::read(&props.plan));
        let action_label = Computed::new(move || crate::read(&props.action_label));
        let dismiss_label = Computed::new(move || crate::read(&props.dismiss_label));
        let default_dismissed = props.default_dismissed;
        let resets_at = Computed::new(move || crate::read(&props.resets_at));
        let reset_what = Computed::new(move || crate::read(&props.reset_what));
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let min_height = Computed::new(move || crate::read(&props.min_height));
        let on_upgrade = props.on_upgrade;
        let can_upgrade = on_upgrade.is_some();
        let on_dismiss = props.on_dismiss;
        let on_reset = props.on_reset;
        let dismissed = Signal::new(default_dismissed);
        let upgrade = crate::evals::scores_parts::OnePress::new(move || status.get());
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(1), move || {
            locked.get() && resets_at.get().is_some()
        });
        let left = move || {
            let _tick = tick.get();
            resets_at.get().map(|deadline| {
                let duration = deadline.duration_since(gui::clock::wall_time()).unwrap_or_default();
                duration
                    .as_secs()
                    .saturating_add(u64::from(duration.subsec_nanos() > 0))
            })
        };

        let _reset = gui::watch(
            move || (locked.get(), resets_at.get(), left() == Some(0)),
            move |(locked, _, due), _| {
                if *locked
                    && *due
                    && let Some(callback) = &on_reset
                {
                    callback();
                }
            },
        );
        let has_dismiss = on_dismiss.is_some();
        let size = Signal::new(Bounds::default());
        let theme = crate::theme::use_chatcn();
        card("limit-paywall")
            .role(Role::Region)
            .aria_label(move || Some(title.get()))
            .position(Position::Relative)
            .min_height(move || min_height.get())
            .child(
                div()
                    .inert(move || locked.get())
                    .aria_hidden(move || locked.get())
                    .opacity(move || {
                        if !locked.get() {
                            1.0
                        } else if treatment.get() == LimitTreatment::Dither {
                            0.18
                        } else {
                            0.0
                        }
                    })
                    .transition(Properties::OPACITY)
                    .duration_ms(move || if crate::motion::reduced() { 150.0 } else { 400.0 })
                    .ease(crate::motion::EASE_OUT)
                    .on_measured(move |gui::Placed { bounds, .. }| {
                        if size.get_untracked() != *bounds {
                            size.set(*bounds);
                        }
                    })
                    .child(children),
            )
            .child(show(
                move || locked.get() && treatment.get() == LimitTreatment::Dither,
                move || {
                    use crate::observability::parts::{Mark, Sketch, sketch};
                    sketch(move || {
                        let area = size.get();
                        let requested = crate::generative_ui::parts::narrow(cell_size.get().max(2.0));
                        // Widen cells when a large result would put more than 128 columns or rows on screen.
                        let cell = requested.max(area.width / 128.0).max(area.height / 128.0);
                        let shade = theme.get().fg_muted.opacity(0.23);
                        let step = cell * 2.0;
                        let mut marks = Vec::new();
                        let mut y = cell / 2.0;
                        let mut offset = 0.0;
                        while y < area.height {
                            let mut x = cell / 2.0 + offset;
                            while x < area.width {
                                marks.push(Mark::Dot {
                                    at: (x, y),
                                    r: cell * 0.25,
                                    color: shade,
                                });
                                x += step;
                            }
                            offset = if offset == 0.0 { cell } else { 0.0 };
                            y += cell;
                        }
                        Sketch { marks, relative: false }
                    })
                    .position(Position::Absolute)
                    .inset(0.0)
                    .aria_hidden(true)
                    .pass_through()
                    .exit_animation(crate::motion::exit(if crate::motion::reduced() { 0.15 } else { 0.4 }))
                },
            ))
            .child(show(
                move || locked.get() && !dismissed.get(),
                move || {
                    let on_upgrade = on_upgrade.clone();
                    let on_dismiss = on_dismiss.clone();
                    card("limit-paywall-offer")
                        .max_width(392.0)
                        .align_self(Align::Center)
                        .animation(crate::motion::enter(0.22))
                        .child(status_line(move || title.get()).text_size(20.0))
                        .child(reading(move || description.get()))
                        .child(reading(move || {
                            plan.with(|plan| {
                                plan.as_ref().map_or_else(String::new, |plan| {
                                    words.message(
                                        "{0} · {1} {2} · {3}",
                                        &[
                                            ("0", plan.name.to_string()),
                                            ("1", plan.price.to_string()),
                                            ("2", plan.period.to_string()),
                                            (
                                                "3",
                                                plan.features.iter().take(3).cloned().collect::<Vec<_>>().join(" · "),
                                            ),
                                        ],
                                    )
                                })
                            })
                        }))
                        .child(show(
                            move || resets_at.get().is_some(),
                            move || {
                                status_line(move || match left() {
                                    Some(0) => words.message("{0} now", &[("0", reset_what.get())]),
                                    Some(seconds) => words.message(
                                        "{0} in {1}:{2}",
                                        &[
                                            ("0", reset_what.get()),
                                            ("1", (seconds / 60).to_string()),
                                            ("2", format!("{:02}", seconds % 60)),
                                        ],
                                    ),
                                    None => String::new(),
                                })
                            },
                        ))
                        .child(show(
                            move || status.get() == LimitStatus::Failed,
                            move || reading(move || error.get()).role(Role::Alert),
                        ))
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                                .named("limit-paywall-upgrade")
                                .disabled(move || {
                                    status.get() == LimitStatus::Processing || upgrade.held() || !can_upgrade
                                })
                                .on_click(move |_| {
                                    if let Some(callback) = &on_upgrade
                                        && status.get() != LimitStatus::Processing
                                        && upgrade.take()
                                    {
                                        callback();
                                    }
                                })
                                .child(reading(move || {
                                    if status.get() == LimitStatus::Processing {
                                        "Upgrading…".to_owned()
                                    } else {
                                        action_label.get()
                                    }
                                })),
                        )
                        .child(has_dismiss.then(|| {
                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                .named("limit-paywall-dismiss")
                                .on_click(move |_| {
                                    dismissed.set(true);
                                    if let Some(callback) = &on_dismiss {
                                        callback();
                                    }
                                })
                                .child(reading(move || dismiss_label.get()))
                        }))
                },
            ))
    })
    .into_element()
}
