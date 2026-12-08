//! Common presentation and interaction code for the second Apps SDK batch.
use super::widget_skeletons::{action, card, column, line};
use crate::generative_ui::parts::{format_money_exact, grouped, minor_digits, narrow};
use gui::prelude::*;
use gui::{Callback, Computed, Div, Element, Scope, Signal, div};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Load state of a widget whose result arrives asynchronously.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppWidgetStatus {
    /// The widget is interactive.
    #[default]
    Ready,
    /// Waiting for the widget's data.
    Loading,
    /// The host could not load the widget.
    Error,
}

/// Builds optional content inside the widget's instance.
pub type AppWidgetSlot = std::rc::Rc<dyn Fn() -> Element>;

pub(super) fn unit_action(name: &'static str, label: &'static str, callback: Option<Callback<()>>) -> Div {
    let disabled = callback.is_none();
    action(
        name,
        move || label.to_owned(),
        move || {
            if let Some(callback) = &callback {
                callback.call(());
            }
        },
    )
    .disabled(disabled)
}

pub(super) fn shell(
    name: &'static str,
    state: impl Fn() -> AppWidgetStatus + Copy + 'static,
    error: impl Fn() -> String + Clone + 'static,
    retry: Option<Callback<()>>,
    content: impl IntoElement,
) -> Div {
    card(name)
        .aria_busy(move || state() == AppWidgetStatus::Loading)
        .child(gui::component::show(
            move || state() == AppWidgetStatus::Loading,
            || column().role(gui::Role::Status).child(line(|| "Loading…".to_owned())),
        ))
        .child(gui::component::show(
            move || state() == AppWidgetStatus::Error,
            move || {
                let mut body = column().role(gui::Role::Alert).child(line(error.clone()));
                if let Some(retry) = &retry {
                    body = body.child(unit_action("app-widget-retry", "Retry", Some(retry.clone())));
                }
                body
            },
        ))
        .child(
            column()
                .display(move || {
                    if state() == AppWidgetStatus::Ready {
                        Display::Flex
                    } else {
                        Display::None
                    }
                })
                .inert(move || state() != AppWidgetStatus::Ready)
                .child(content),
        )
}

pub(super) fn money(amount: f64, currency: &str, locale: &str) -> String {
    if crate::observability::parts::comma_locale(locale) {
        let amount = grouped(amount, minor_digits(currency), false)
            .replace(',', "\u{202f}")
            .replace('.', ",");
        format!("{amount}\u{a0}{currency}")
    } else {
        format_money_exact(amount, currency)
    }
}

pub(super) fn unix_seconds(now: SystemTime) -> i64 {
    match now.duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(error) => i64::try_from(error.duration().as_secs())
            .unwrap_or(i64::MAX)
            .saturating_neg(),
    }
}

pub(super) fn clock_text(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    if hours == 0 {
        format!("{minutes:02}:{seconds:02}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
    }
}

/// A timer's public state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppTimerStatus {
    /// Ready to start.
    #[default]
    Idle,
    /// The countdown is moving.
    Running,
    /// The timer has time left and can resume.
    Paused,
    /// The deadline was reached.
    Done,
}

#[derive(Clone, Copy)]
pub(super) struct Timer {
    scope: Scope,
    scheduled: Signal<Option<gui::clock::TimerId>>,
    deadline: Signal<u64>,
    pub(super) remaining: Signal<u64>,
    pub(super) status: Signal<AppTimerStatus>,
}

impl Timer {
    pub(super) fn new(seconds: u64) -> Self {
        Self {
            scope: Scope::new(),
            scheduled: Signal::new(None),
            deadline: Signal::new(0),
            remaining: Signal::new(seconds),
            status: Signal::new(AppTimerStatus::Idle),
        }
    }
    fn cancel(self) {
        if let Some(timer) = self.scheduled.get_untracked() {
            gui::clock::cancel(timer);
        }
        self.scheduled.set(None);
    }
    pub(super) fn reset(self, seconds: u64) {
        self.cancel();
        gui::batch(|| {
            self.remaining.set(seconds);
            self.status.set(AppTimerStatus::Idle);
        });
    }
    pub(super) fn pause(self) {
        if self.status.get_untracked() != AppTimerStatus::Running {
            return;
        }
        self.cancel();
        let left = self
            .deadline
            .get_untracked()
            .saturating_sub(gui::clock::current_nanos())
            .div_ceil(1_000_000_000);
        gui::batch(|| {
            self.remaining.set(left);
            self.status.set(AppTimerStatus::Paused);
        });
    }
    pub(super) fn start(self, seconds: u64, done: Option<Callback<()>>) {
        self.cancel();
        let deadline = gui::clock::current_nanos().saturating_add(seconds.saturating_mul(1_000_000_000));
        gui::batch(|| {
            self.deadline.set(deadline);
            self.remaining.set(seconds);
            self.status.set(AppTimerStatus::Running);
        });
        self.tick(done);
    }
    fn tick(self, done: Option<Callback<()>>) {
        let nanos = self
            .deadline
            .get_untracked()
            .saturating_sub(gui::clock::current_nanos());
        let left = nanos.div_ceil(1_000_000_000);
        self.remaining.set(left);
        if nanos == 0 {
            self.scheduled.set(None);
            self.status.set(AppTimerStatus::Done);
            if let Some(done) = done {
                done.call(());
            }
            return;
        }
        let period = nanos.saturating_sub(left.saturating_sub(1).saturating_mul(1_000_000_000));
        self.scheduled.set(Some(self.scope.run(|| {
            gui::clock::after(Duration::from_nanos(period.max(1)), move || self.tick(done.clone()))
        })));
    }
}

pub(super) fn list<T: Clone + PartialEq + 'static, E: IntoElement>(
    rows: Computed<Vec<T>>,
    key: impl Fn(&T) -> String + 'static,
    estimate: f32,
    max_height: f32,
    view: impl Fn(Computed<Option<T>>) -> E + 'static,
) -> Div {
    let state = gui::ListState::new(estimate);
    state.fit_rows(Some(max_height));
    gui::virtual_each(
        &state,
        move || rows.with(|rows| u64::try_from(rows.len()).unwrap_or(u64::MAX)),
        move |index| {
            rows.with(|rows| {
                usize::try_from(index)
                    .ok()
                    .and_then(|index| rows.get(index))
                    .map_or(index, |item| gui::key_of(&key(item)))
            })
        },
        move |row| {
            view(Computed::new(move || {
                rows.with(|rows| {
                    usize::try_from(row.index())
                        .ok()
                        .and_then(|index| rows.get(index))
                        .cloned()
                })
            }))
        },
    )
}

pub(super) fn range(
    name: &'static str,
    title: String,
    limits: (f64, f64, f64),
    read: impl Fn() -> f64 + Copy + 'static,
    disabled: impl Fn() -> bool + 'static,
    value_text: impl Fn(f64) -> String + 'static,
    set: impl Fn(f64) + 'static,
) -> Div {
    use primitives::slider::{Slider, SliderConfig};
    let (min, max, step) = limits;
    let model = gui::use_model(
        gui::Bind::value(move || vec![read()]).on_change(move |values: Vec<f64>| {
            if let Some(value) = values.first().copied() {
                set(value);
            }
        }),
    );
    let direction = primitives::use_direction(None);
    let slider = Slider::new(model, direction);
    slider.set_config(SliderConfig::default().min(min).max(max).step(step));
    let available = move || primitives::Availability::from_disabled(disabled());
    slider.set_availability(gui::untrack(&available));
    let _availability = gui::watch(available, move |value, _| slider.set_availability(*value));
    let c = crate::use_chatcn();
    let fraction = move || narrow(slider.fraction(0)).clamp(0.0, 1.0);
    let thumb = slider
        .thumb(
            div()
                .named(name)
                .position(Position::Absolute)
                .top(px(10.0))
                .width(14.0)
                .height(14.0)
                .radius(7.0)
                .background(move || c.get().primary)
                .left(move || {
                    let fraction = if direction.tracked() == Direction::Rtl {
                        1.0 - fraction()
                    } else {
                        fraction()
                    };
                    Length::calc(fraction, -14.0 * fraction)
                })
                .with_interaction(|node, interaction| {
                    node.ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().primary)))
                }),
            0,
        )
        .aria_label(Some(title))
        .aria_value_range(move || {
            gui::ValueRange::default()
                .min(min)
                .max(max)
                .now(Some(read()))
                .text(Some(value_text(read())))
        });
    slider.root(
        div()
            .position(Position::Relative)
            .height(34.0)
            .min_width(120.0)
            .child(
                div()
                    .position(Position::Absolute)
                    .top(px(16.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .height(2.0)
                    .background(move || c.get().border),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .top(px(16.0))
                    .height(2.0)
                    .width(move || pct(100.0 * fraction()))
                    .left(move || {
                        if direction.tracked() == Direction::Rtl {
                            pct(100.0 * (1.0 - fraction()))
                        } else {
                            px(0.0)
                        }
                    })
                    .background(move || c.get().primary),
            )
            .child(thumb),
    )
}

pub(super) fn stroke(points: &[(f32, f32)], color: gui::Color, width: f32) -> Option<gui::Figure> {
    let (&(x, y), points) = points.split_first()?;
    let path = points
        .iter()
        .fold(gui::Path::builder().move_to(x, y), |path, &(x, y)| path.line_to(x, y));
    Some(path.stroke(color, width))
}

pub(super) fn radios(
    name: &'static str,
    title: &'static str,
    options: impl Fn() -> Vec<(String, String, bool)> + 'static,
    value: impl Fn() -> Option<String> + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    on_change: impl Fn(String) + 'static,
) -> Div {
    let model = gui::use_model(gui::Bind::value(value).on_change(move |value: Option<String>| {
        if let Some(value) = value
            && !disabled()
        {
            on_change(value);
        }
    }));
    let radios = primitives::radio_group::RadioGroup::new(model, primitives::use_direction(None));
    let c = crate::use_chatcn();
    radios.root(
        column().aria_label(title).child(gui::component::each(
            options,
            |option| option.0.clone(),
            move |row| {
                let id = row.key();
                let check = id.clone();
                radios.item_bound(
                    div()
                        .named(name)
                        .min_height(44.0)
                        .padding_x(10.0)
                        .padding_y(8.0)
                        .border(1.0)
                        .radius(move || c.get().radius.md)
                        .border_color(move || {
                            if value().as_ref() == Some(&check) {
                                c.get().primary
                            } else {
                                c.get().border
                            }
                        })
                        .aria_invalid(move || row.with_item(|item| item.2))
                        .child(line(move || row.with_item(|item| item.1.clone()))),
                    move || id.clone(),
                    gui::FocusHandle::new(),
                    move || primitives::Availability::from_disabled(disabled()),
                )
            },
        )),
        Some(Axis::Vertical),
        false,
    )
}

pub(super) fn money_minor(minor: u64, currency: &str, locale: &str) -> String {
    let digits = minor_digits(currency);
    let scale = 10_u64.saturating_pow(u32::try_from(digits).unwrap_or(2));
    let whole = minor.checked_div(scale).unwrap_or(0).to_string();
    let comma = crate::observability::parts::comma_locale(locale);
    let grouping = if comma { '\u{202f}' } else { ',' };
    let mut value = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && whole.len().saturating_sub(index).is_multiple_of(3) {
            value.push(grouping);
        }
        value.push(ch);
    }
    if digits > 0 {
        value.push(if comma { ',' } else { '.' });
        value.push_str(&format!("{:0digits$}", minor.checked_rem(scale).unwrap_or(0)));
    }
    format!("{value} {currency}")
}
