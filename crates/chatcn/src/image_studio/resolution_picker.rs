//! Choose output dimensions with a megapixel policy.

use super::studio_parts::{binding, handler, reactive};
use super::studio_parts::{button, card, checked, heading, row, step_index};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Role, text_bound};

/// Named long-edge size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionSize {
    /// Pixel count.
    pub value: u32,
    /// Visible label.
    pub label: String,
}
impl ResolutionSize {
    fn defaults() -> Vec<Self> {
        [(1024, "1K"), (1536, "1.5K"), (2048, "2K")]
            .map(|(value, label)| Self {
                value,
                label: label.into(),
            })
            .to_vec()
    }
}
/// Requested base size and scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionValue {
    /// Base long edge.
    pub size: u32,
    /// Upscale multiplier.
    pub upscale: u32,
}
impl Default for ResolutionValue {
    fn default() -> Self {
        Self { size: 1024, upscale: 1 }
    }
}
/// Normalized output and plan eligibility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolutionChoice {
    /// Full width.
    pub width: u32,
    /// Full height.
    pub height: u32,
    /// Policy denies this choice.
    pub locked: bool,
    /// Selected base and multiplier.
    pub value: ResolutionValue,
}
/// Compute snapped dimensions and enforce the megapixel budget.
pub fn resolution_choice(value: ResolutionValue, aspect: &str, step: u32, max: Option<f64>) -> ResolutionChoice {
    let (w, h) = aspect
        .split_once(':')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?.max(1), h.parse::<u32>().ok()?.max(1))))
        .unwrap_or((1, 1));
    let edge = u64::from(value.size.max(1));
    let snap = u64::from(step.max(1));
    let side = |n| {
        let raw = edge
            .saturating_mul(u64::from(n))
            .checked_div(u64::from(w.max(h)))
            .unwrap_or(edge);
        let n = raw
            .saturating_add(snap / 2)
            .checked_div(snap)
            .unwrap_or(1)
            .max(1)
            .saturating_mul(snap);
        u32::try_from(n.saturating_mul(u64::from(value.upscale.max(1)))).unwrap_or(u32::MAX)
    };
    let (width, height) = (side(w), side(h));
    let locked =
        max.is_some_and(|limit| !limit.is_finite() || f64::from(width) * f64::from(height) > limit * 1_000_000.0);
    ResolutionChoice {
        width,
        height,
        locked,
        value,
    }
}
fn describe(choice: ResolutionChoice) -> String {
    format!(
        "{} × {} · {:.1} MP{}",
        choice.width,
        choice.height,
        f64::from(choice.width) * f64::from(choice.height) / 1_000_000.0,
        if choice.locked { " · Above plan limit" } else { "" }
    )
}
/// Configuration for resolution picker.
#[non_exhaustive]
#[derive(Clone)]
pub struct ResolutionPickerProps {
    /// Aspect as width:height.
    pub aspect_ratio: Value<String>,
    /// Long-edge options.
    pub sizes: Value<Vec<ResolutionSize>>,
    /// Upscale multipliers.
    pub upscales: Value<Vec<u32>>,
    /// Base size and multiplier.
    pub value: Bind<ResolutionValue>,
    /// Pure cost calculation.
    pub cost: Option<std::rc::Rc<dyn Fn(ResolutionChoice) -> u32>>,
    /// Plan output limit.
    pub max_megapixels: Value<Option<f64>>,
    /// Upgrade action label.
    pub upgrade_plan: Value<String>,
    /// Request plan information for a locked choice.
    pub on_upgrade: Option<Callback<ResolutionChoice>>,
    /// Dimension snap step.
    pub step: Value<u32>,
}

impl Default for ResolutionPickerProps {
    fn default() -> Self {
        Self {
            aspect_ratio: Value::Fixed("1:1".into()),
            sizes: Value::Fixed(ResolutionSize::defaults()),
            upscales: Value::Fixed(vec![1, 2, 4]),
            value: Bind::default_value(ResolutionValue::default()),
            cost: None,
            max_megapixels: Value::Fixed(None),
            upgrade_plan: Value::Fixed("Upgrade plan".into()),
            on_upgrade: None,
            step: Value::Fixed(64),
        }
    }
}

impl ResolutionPickerProps {
    setters!(cost: Option<std::rc::Rc<dyn Fn(ResolutionChoice) -> u32>>);
    reactive!(aspect_ratio: String, sizes: Vec<ResolutionSize>, upscales: Vec<u32>, max_megapixels: Option<f64>, upgrade_plan: String, step: u32);
    handler!(on_upgrade: ResolutionChoice);
    binding!(value, ResolutionValue, value_model, default_value, on_value_change);
}

/// Choose output dimensions with a megapixel policy.
pub fn resolution_picker(props: ResolutionPickerProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let ratio = props.aspect_ratio;
        let step = props.step;
        let limit = props.max_megapixels;
        let choice = std::rc::Rc::new(move |value| resolution_choice(value, &read(&ratio), read(&step), read(&limit)));
        let preferred = move || model.get().unwrap_or_default();
        let apply = {
            let choice = choice.clone();
            move |v| {
                if !choice(v).locked {
                    model.set(v);
                }
            }
        };
        let apply_size = apply.clone();
        let apply_scale = apply.clone();
        let click_scale = apply.clone();
        let sizes = props.sizes;
        let size_keys = sizes.clone();
        let scales = props.upscales;
        let scale_keys = scales.clone();
        let next_size = choice.clone();
        let next_scale = choice.clone();
        let size_choice = choice.clone();
        let scale_choice = choice.clone();
        let cost = props.cost;
        let upgrade = props.on_upgrade;
        let upgrade_label = props.upgrade_plan;
        card()
            .named("resolution-picker")
            .child(heading("Output size"))
            .child(
                row(4.0)
                    .role(Role::RadioGroup)
                    .aria_label("Long edge")
                    .on_key_down(move |e| {
                        let available: Vec<_> = read(&size_keys)
                            .into_iter()
                            .filter(|s| {
                                !next_size(ResolutionValue {
                                    size: s.value,
                                    ..preferred()
                                })
                                .locked
                            })
                            .collect();
                        let i = available.iter().position(|s| s.value == preferred().size).unwrap_or(0);
                        if let Some(s) = step_index(i, available.len(), e).and_then(|i| available.get(i)) {
                            apply_size(ResolutionValue {
                                size: s.value,
                                ..preferred()
                            });
                            true
                        } else {
                            false
                        }
                    })
                    .child(each(
                        move || read(&sizes),
                        |s| s.value,
                        move |item| {
                            let value = item.key();
                            let options = size_choice.clone();
                            let choice = move || {
                                options(ResolutionValue {
                                    size: value,
                                    ..preferred()
                                })
                            };
                            let allowed = choice.clone();
                            let apply = apply.clone();
                            button("resolution-picker-size", move || item.with_item(|s| s.label.clone()))
                                .role(Role::RadioButton)
                                .tab_stop(move || preferred().size == value)
                                .aria_checked(move || checked(preferred().size == value))
                                .disabled(move || allowed().locked)
                                .aria_description(move || describe(choice()))
                                .on_click(move |_| {
                                    apply(ResolutionValue {
                                        size: value,
                                        ..preferred()
                                    })
                                })
                        },
                    )),
            )
            .child(
                row(4.0)
                    .role(Role::RadioGroup)
                    .aria_label("Upscale")
                    .on_key_down(move |e| {
                        let available: Vec<_> = read(&scale_keys)
                            .into_iter()
                            .filter(|s| {
                                !next_scale(ResolutionValue {
                                    upscale: *s,
                                    ..preferred()
                                })
                                .locked
                            })
                            .collect();
                        let i = available.iter().position(|s| *s == preferred().upscale).unwrap_or(0);
                        if let Some(s) = step_index(i, available.len(), e).and_then(|i| available.get(i)) {
                            apply_scale(ResolutionValue {
                                upscale: *s,
                                ..preferred()
                            });
                            true
                        } else {
                            false
                        }
                    })
                    .child(each(
                        move || read(&scales),
                        |s| *s,
                        move |item| {
                            let s = item.key();
                            let option = scale_choice.clone();
                            let allowed = move || {
                                option(ResolutionValue {
                                    upscale: s,
                                    ..preferred()
                                })
                            };
                            let change = click_scale.clone();
                            button("resolution-picker-upscale", move || format!("{s}×"))
                                .role(Role::RadioButton)
                                .tab_stop(move || preferred().upscale == s)
                                .aria_checked(move || checked(preferred().upscale == s))
                                .disabled(move || allowed().locked)
                                .on_click(move |_| {
                                    change(ResolutionValue {
                                        upscale: s,
                                        ..preferred()
                                    })
                                })
                        },
                    )),
            )
            .child(
                text_bound({
                    let choice = choice.clone();
                    move || {
                        let selected = choice(preferred());
                        let name = describe(selected);
                        if let Some(f) = &cost {
                            format!("{name} · {} credits", f(selected))
                        } else {
                            name
                        }
                    }
                })
                .role(Role::Status),
            )
            .child(show(
                {
                    let choice = choice.clone();
                    move || choice(preferred()).locked
                },
                move || {
                    let upgrade = upgrade.clone();
                    let text = upgrade_label.clone();
                    let choice = choice.clone();
                    button("resolution-picker-upgrade", move || read(&text)).on_click(move |_| {
                        if let Some(f) = &upgrade {
                            f.call(choice(preferred()));
                        }
                    })
                },
            ))
    })
    .into_element()
}
