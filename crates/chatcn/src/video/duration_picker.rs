//! Model-bounded clip length and pricing shared by the video composers.
use super::parts::{
    Range, action, clamp, col, local, narrow, panel, picture, positive, range, ratio, row, status, title, toggle,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Signal};
/// Allowed clip lengths and the fallback price.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoModelLimits {
    /// The min seconds for this record.
    pub min_seconds: f64,
    /// The max seconds for this record.
    pub max_seconds: f64,
    /// The step for this record.
    pub step: f64,
    /// The credits per second for this record.
    pub credits_per_second: f64,
    /// The base credits for this record.
    pub base_credits: f64,
}
impl Default for VideoModelLimits {
    fn default() -> Self {
        Self {
            min_seconds: 1.0,
            max_seconds: 10.0,
            step: 1.0,
            credits_per_second: 1.0,
            base_credits: Default::default(),
        }
    }
}
impl VideoModelLimits {
    setters!(min_seconds: f64, max_seconds: f64, step: f64, credits_per_second: f64, base_credits: f64);
}
/// Inputs for [`duration_picker`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DurationPickerProps {
    /// The value for this configuration.
    pub value: Option<f64>,
    /// Initial value when uncontrolled.
    pub default_value: f64,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<f64>>,
    /// The presets for this configuration.
    pub presets: Vec<f64>,
    /// The allow custom for this configuration.
    pub allow_custom: bool,
    /// The limits for this configuration.
    pub limits: VideoModelLimits,
    /// The get cost for this configuration.
    pub get_cost: Option<gui::Derive<f64, f64>>,
    /// The balance for this configuration.
    pub balance: Option<f64>,
    /// The model name for this configuration.
    pub model_name: String,
    /// Display label.
    pub label: String,
    /// The custom label for this configuration.
    pub custom_label: String,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
    /// The frames for this configuration.
    pub frames: Vec<gui::ImageSource>,
    /// The seconds for this configuration.
    pub seconds: Option<f64>,
    /// The timeline for this configuration.
    pub timeline: bool,
}
impl Default for DurationPickerProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: 5.0,
            on_value_change: Default::default(),
            presets: vec![5.0, 10.0],
            allow_custom: true,
            limits: Default::default(),
            get_cost: Default::default(),
            balance: Default::default(),
            model_name: Default::default(),
            label: "Clip length".into(),
            custom_label: "Custom".into(),
            disabled: Default::default(),
            locale: Default::default(),
            frames: Default::default(),
            seconds: Default::default(),
            timeline: Default::default(),
        }
    }
}
impl DurationPickerProps {
    setters!(value: Option<f64>, default_value: f64, presets: Vec<f64>, allow_custom: bool, limits: VideoModelLimits, get_cost: Option<gui::Derive<f64,f64>>, balance: Option<f64>, model_name: String, label: String, custom_label: String, disabled: bool, locale: String, frames: Vec<gui::ImageSource>, seconds: Option<f64>, timeline: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the duration picker.
pub fn duration_picker<M>(props: impl IntoValue<DurationPickerProps, M>) -> Element {
    let props: Value<DurationPickerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let (value, set) = local(data.with_untracked(|p| p.default_value), move || data.with(|p| p.value));
        let at = move || data.with(|p| p.limits.snap(value()));
        let disabled = move || data.with(|p| p.disabled);
        let choose = move |v| {
            if !gui::untrack(disabled) {
                let next = latest.now(|p| p.limits.snap(v));
                set(next, latest.now(|p| p.on_value_change.clone()));
            }
        };
        let cost = move |v| price(data.with(|p| p.get_cost.clone()), data.with(|p| p.limits.cost(v)), v);
        let custom = Signal::new(false);
        panel("duration-picker")
            .child(title(move || data.with(|p| p.label.clone())))
            .child(row(5.0).flex_wrap(true).child(super::parts::keyed(
                move || data.with(|p| p.presets.iter().copied().filter(|v| v.is_finite()).collect::<Vec<_>>()),
                |v| v.to_bits(),
                move |preset| {
                    let seconds = move || preset.item();
                    let fits = move || data.with(|p| p.limits.allows(seconds()));
                    toggle(
                        action(
                            "duration-picker-preset",
                            move || format!("{} s · {} credits", seconds(), cost(seconds())),
                            disabled,
                            move || {
                                if gui::untrack(fits) {
                                    custom.set(false);
                                    choose(gui::untrack(seconds));
                                }
                            },
                        )
                        .unavailable(move || !fits())
                        .aria_label(move || {
                            Some(if fits() {
                                format!("{} seconds, {} credits", seconds(), cost(seconds()))
                            } else {
                                format!("{} seconds, outside the model range", seconds())
                            })
                        })
                        .on_key_down(move |e| {
                            if gui::untrack(disabled) {
                                return false;
                            }
                            preset_key(e, at, data, choose)
                        }),
                        move || !custom.get() && at() == seconds(),
                    )
                },
            )))
            .child(show(
                move || data.with(|p| p.allow_custom && !p.timeline),
                move || {
                    toggle(
                        action(
                            "duration-picker-custom",
                            move || data.with(|p| p.custom_label.clone()),
                            disabled,
                            move || custom.set(!custom.get_untracked()),
                        ),
                        move || custom.get(),
                    )
                },
            ))
            .child(show(
                move || data.with(|p| p.timeline || (p.allow_custom && custom.get())),
                move || {
                    col(5.0)
                        .child(show(move || data.with(|p| p.timeline), move || film(data, at)))
                        .child(range(
                            "duration-picker-length",
                            || "Clip length".into(),
                            at,
                            move || {
                                data.with(|p| {
                                    let (min, max) = p.limits.bounds();
                                    Range {
                                        min,
                                        max,
                                        step: p.limits.increment(),
                                        shift: p.limits.increment(),
                                        page: p.limits.increment() * 5.0,
                                    }
                                })
                            },
                            move || format!("{} seconds, {} credits", at(), cost(at())),
                            disabled,
                            choose,
                        ))
                },
            ))
            .child(status(move || {
                data.with(|p| {
                    let credits = cost(at());
                    p.balance.map_or_else(
                        || format!("{credits} credits"),
                        |balance| {
                            if credits > balance {
                                format!("Need {} more credits", credits - balance)
                            } else {
                                format!("{credits} credits · {} left", balance - credits)
                            }
                        },
                    )
                })
            }))
            .child(gui::text_bound(move || {
                data.with(|p| {
                    let (min, max) = p.limits.bounds();
                    format!(
                        "{} supports {min}–{max} seconds",
                        if p.model_name.is_empty() {
                            "This model"
                        } else {
                            &p.model_name
                        }
                    )
                })
            }))
    })
    .into_element()
}

impl VideoModelLimits {
    /// Ordered positive endpoints.
    #[must_use]
    pub fn bounds(&self) -> (f64, f64) {
        let lo = positive(self.min_seconds);
        (lo, positive(self.max_seconds).max(lo))
    }
    /// Step size in seconds.
    #[must_use]
    pub fn increment(&self) -> f64 {
        if self.step.is_finite() && self.step > 0.0 {
            self.step
        } else {
            1.0
        }
    }
    /// Snap relative to the model's minimum and keep its actual upper endpoint reachable.
    #[must_use]
    pub fn snap(&self, seconds: f64) -> f64 {
        let (lo, hi) = self.bounds();
        let value = clamp(seconds, lo, hi);
        if value == hi {
            return hi;
        }
        let step = self.increment();
        clamp(lo + ((value - lo) / step).round() * step, lo, hi)
    }
    /// Whether a preset is representable at this model's step.
    #[must_use]
    pub fn allows(&self, seconds: f64) -> bool {
        let (lo, hi) = self.bounds();
        seconds.is_finite() && (lo..=hi).contains(&seconds) && (self.snap(seconds) - seconds).abs() < 0.000_001
    }
    /// Fallback credits at this length.
    #[must_use]
    pub fn cost(&self, seconds: f64) -> f64 {
        positive(self.base_credits) + positive(self.credits_per_second) * self.snap(seconds)
    }
}
/// Provide price handling for duration picker props.
pub(super) fn price<T: 'static>(custom: Option<gui::Derive<T, f64>>, fallback: f64, value: T) -> f64 {
    custom
        .map(|f| f.call(value))
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(fallback)
}
fn preset_key(
    e: &gui::KeyEvent,
    at: impl Fn() -> f64,
    data: Computed<DurationPickerProps>,
    choose: impl Fn(f64),
) -> bool {
    let forward = if e.is(gui::NamedKey::ArrowRight) {
        true
    } else if e.is(gui::NamedKey::ArrowLeft) {
        false
    } else {
        return false;
    };
    let current = gui::untrack(at);
    let candidate = data.with_untracked(|p| {
        let mut v = p
            .presets
            .iter()
            .copied()
            .filter(|v| p.limits.allows(*v))
            .collect::<Vec<_>>();
        v.sort_by(f64::total_cmp);
        if forward {
            v.iter().copied().find(|v| *v > current).or_else(|| v.first().copied())
        } else {
            v.iter()
                .rev()
                .copied()
                .find(|v| *v < current)
                .or_else(|| v.last().copied())
        }
    });
    if let Some(v) = candidate {
        choose(v);
    }
    true
}
fn film(data: Computed<DurationPickerProps>, at: impl Fn() -> f64 + Copy + 'static) -> Div {
    let c = crate::use_chatcn();
    let span = move || {
        data.with(|p| {
            p.seconds.unwrap_or_else(|| {
                p.presets
                    .iter()
                    .copied()
                    .filter(|v| v.is_finite())
                    .fold(p.limits.bounds().1, f64::max)
            })
        })
    };
    row(0.0)
        .height(50.0)
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .child(
            row(1.0)
                .width(move || pct(narrow(ratio(at(), span()) * 100.0)))
                .overflow(Overflow::Hidden)
                .child(each(
                    move || (0..data.with(|p| p.frames.len().min(24))).collect::<Vec<_>>(),
                    |i| *i,
                    move |i| {
                        let index = i.key();
                        picture(
                            move || data.with(|p| p.frames.get(index).cloned()),
                            || "Film still".into(),
                            || 50.0,
                        )
                        .width(52.0)
                        .flex_shrink(0.0)
                        .aria_hidden(true)
                    },
                )),
        )
        .child(
            gui::div()
                .position(Position::Absolute)
                .left(move || pct(narrow(ratio(at(), span()) * 100.0)))
                .width(2.0)
                .height(50.0)
                .background(move || c.get().accent),
        )
}
/// Render the length as a film ruler.
pub fn duration_timeline<M>(props: impl IntoValue<DurationPickerProps, M>) -> Element {
    let props: Value<DurationPickerProps> = props.into_value();
    duration_picker(move || crate::read(&props).timeline(true))
}
