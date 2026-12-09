//! Choose a generation count and inspect its contact sheet.

use super::studio_parts::{StudioStatus, action, button, card, character, checked, col, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Key, NamedKey, Role, text_bound};

/// Stepper density.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatchStepperVariant {
    /// Include cost.
    #[default]
    Default,
    /// Only the numeric controls.
    Compact,
}
/// Contact sheet aspect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatchAspect {
    /// Square tiles.
    #[default]
    Square,
    /// Portrait tiles.
    Portrait,
    /// Landscape tiles.
    Landscape,
}
impl BatchAspect {
    fn width(self) -> f32 {
        match self {
            Self::Square => 64.0,
            Self::Portrait => 50.0,
            Self::Landscape => 94.0,
        }
    }
}
/// One contact sheet slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchFrame {
    /// Stable id.
    pub id: String,
    /// Decoded result.
    pub src: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// Render status.
    pub status: StudioStatus,
    /// Progress percentage.
    pub progress: Option<u16>,
    /// Placeholder rather than submitted work.
    pub planned: bool,
}
#[derive(Clone, Debug, PartialEq)]
struct FrameKey(BatchFrame);
impl Eq for FrameKey {}
impl FrameKey {
    fn actual(frame: &BatchFrame) -> Self {
        Self(frame.clone())
    }
    fn planned(at: usize) -> Self {
        Self(BatchFrame {
            id: format!("planned:{at}"),
            planned: true,
            ..Default::default()
        })
    }
}
/// Configuration for batch stepper.
#[non_exhaustive]
#[derive(Clone)]
pub struct BatchStepperProps {
    /// Image count.
    pub value: Bind<u32>,
    /// Minimum.
    pub min: Value<u32>,
    /// Maximum.
    pub max: Value<u32>,
    /// Unit cost.
    pub credits_per_image: Value<u32>,
    /// Available credits.
    pub balance: Value<Option<u32>>,
    /// Top up credits.
    pub on_top_up: Option<Callback<()>>,
    /// Full or compact display.
    pub variant: Value<BatchStepperVariant>,
    /// Accessible name.
    pub label: Value<String>,
    /// Unit label.
    pub units: Value<String>,
    /// Lock editing.
    pub disabled: Value<bool>,
    /// Contact sheet count.
    pub count: Bind<u32>,
    /// Generation frames.
    pub frames: Value<Vec<BatchFrame>>,
    /// Affordable frame count.
    pub affordable: Value<Option<u32>>,
    /// Frame shape.
    pub aspect: Value<BatchAspect>,
    /// Frames per row.
    pub columns: Value<u16>,
    /// Chosen frame id.
    pub selected: Bind<Option<String>>,
    /// Retry a failed frame.
    pub on_retry: Option<Callback<String>>,
}

impl Default for BatchStepperProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value(1),
            min: Value::Fixed(1),
            max: Value::Fixed(8),
            credits_per_image: Value::Fixed(1),
            balance: Value::Fixed(None),
            on_top_up: None,
            variant: Value::Fixed(BatchStepperVariant::Default),
            label: Value::Fixed("Image count".into()),
            units: Value::Fixed("images".into()),
            disabled: Value::Fixed(false),
            count: Bind::default_value(0),
            frames: Value::Fixed(Vec::new()),
            affordable: Value::Fixed(None),
            aspect: Value::Fixed(BatchAspect::Square),
            columns: Value::Fixed(4),
            selected: Bind::default_value(None),
            on_retry: None,
        }
    }
}

impl BatchStepperProps {
    reactive!(min: u32, max: u32, credits_per_image: u32, balance: Option<u32>, variant: BatchStepperVariant, label: String, units: String, disabled: bool, frames: Vec<BatchFrame>, affordable: Option<u32>, aspect: BatchAspect, columns: u16);
    handler!(on_top_up: (), on_retry: String);
    binding!(value, u32, value_model, default_value, on_value_change);
    binding!(count, u32, count_model, default_count, on_count_change);
    binding!(selected, Option<String>, selected_model, default_selected, on_select);
}

/// Choose a generation count and inspect its contact sheet.
pub fn batch_stepper(props: BatchStepperProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let count = use_model(props.count);
        let selected = use_model(props.selected);
        let min = props.min;
        let max = props.max;
        let limits = move || {
            let min = read(&min);
            (min, read(&max).max(min))
        };
        let limits = std::rc::Rc::new(limits);
        let display = {
            let limits = limits.clone();
            move || {
                let (min, max) = limits();
                model.get().unwrap_or(min).clamp(min, max)
            }
        };
        let display = std::rc::Rc::new(display);
        let disabled = Computed::new(move || read(&props.disabled));
        let set = {
            let limits = limits.clone();
            move |n: u32| {
                if !disabled.get() {
                    let (min, max) = limits();
                    model.set(n.clamp(min, max));
                }
            }
        };
        let plus = set.clone();
        let minus = set.clone();
        let readout = display.clone();
        let increase = display.clone();
        let decrease = display.clone();
        let amount = display.clone();
        let label = props.label;
        let cost = Computed::new(move || amount().saturating_mul(read(&props.credits_per_image)));
        let balance = Computed::new(move || read(&props.balance));
        let low = move || balance.get().is_some_and(|b| b < cost.get());
        let frames = props.frames;
        let afford = props.affordable;
        let columns = props.columns;
        let aspect = props.aspect;
        let c = crate::use_chatcn();
        card()
            .named("batch-stepper")
            .child(
                row(4.0)
                    .disabled(move || disabled.get())
                    .child(
                        action("batch-stepper-minus", "−", move || {
                            minus(decrease().saturating_sub(1))
                        })
                        .tab_stop(false),
                    )
                    .child(
                        button("batch-stepper-value", move || readout().to_string())
                            .role(Role::SpinButton)
                            .aria_label(move || Some(read(&label)))
                            .aria_value_range({
                                let display = display.clone();
                                let limits = limits.clone();
                                let units = props.units;
                                move || {
                                    let (min, max) = limits();
                                    gui::ValueRange::default()
                                        .min(f64::from(min))
                                        .max(f64::from(max))
                                        .now(Some(f64::from(display())))
                                        .text(Some(format!("{} {}, {} credits", display(), read(&units), cost.get())))
                                }
                            })
                            .on_key_down(move |e| {
                                let n = display();
                                let (min, max) = limits();
                                let next = match e.key {
                                    Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) => n.saturating_add(1),
                                    Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) => n.saturating_sub(1),
                                    Key::Named(NamedKey::PageUp) => n.saturating_add(4),
                                    Key::Named(NamedKey::PageDown) => n.saturating_sub(4),
                                    Key::Named(NamedKey::Home) => min,
                                    Key::Named(NamedKey::End) => max,
                                    _ if character(e, "+") => n.saturating_add(1),
                                    _ if character(e, "-") => n.saturating_sub(1),
                                    _ => {
                                        if let Key::Character(key) = &e.key {
                                            if let Ok(n) = key.parse::<u32>() {
                                                n
                                            } else {
                                                return false;
                                            }
                                        } else {
                                            return false;
                                        }
                                    }
                                };
                                set(next);
                                true
                            }),
                    )
                    .child(
                        action("batch-stepper-plus", "+", move || plus(increase().saturating_add(1))).tab_stop(false),
                    ),
            )
            .child(show(
                move || read(&props.variant) == BatchStepperVariant::Default,
                move || {
                    row(5.0)
                        .child(
                            text_bound(move || {
                                if let Some(available) = balance.get() {
                                    format!("{} credits · {available} available", cost.get())
                                } else {
                                    format!("{} credits", cost.get())
                                }
                            })
                            .role(Role::Status)
                            .text_color(move || {
                                if low() {
                                    c.get().status.amber.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                        )
                        .child(show(low, {
                            let top_up = props.on_top_up.clone();
                            move || {
                                col(0.0).children(top_up.clone().into_iter().map(|f| {
                                    action("batch-stepper-top-up", "Top up", move || {
                                        f.call(());
                                    })
                                }))
                            }
                        }))
                },
            ))
            .child(col(5.0).role(Role::Group).aria_label("Contact sheet").child(each(
                move || {
                    let frames = read(&frames);
                    let len = u32::try_from(frames.len()).unwrap_or(u32::MAX);
                    let n = count.get().unwrap_or_default().max(len).min(128);
                    let columns = usize::from(read(&columns).max(1));
                    (0..usize::try_from(n).unwrap_or_default())
                        .collect::<Vec<_>>()
                        .chunks(columns)
                        .map(|indices| {
                            indices
                                .iter()
                                .map(|i| {
                                    frames
                                        .get(*i)
                                        .map(FrameKey::actual)
                                        .unwrap_or_else(|| FrameKey::planned(*i))
                                })
                                .collect::<Vec<_>>()
                        })
                        .enumerate()
                        .collect()
                },
                |(i, _)| *i,
                move |group| {
                    let afford = afford.clone();
                    let aspect = aspect.clone();
                    let retry = props.on_retry.clone();
                    row(6.0).child(each(
                        move || group.with_item(|(_, r)| r.clone()),
                        |f| f.0.id.clone(),
                        move |item| {
                            let afford = afford.clone();
                            let aspect = aspect.clone();
                            let retry = retry.clone();
                            let slot = move || {
                                group
                                    .index()
                                    .saturating_mul(group.with_item(|(_, r)| r.len()))
                                    .saturating_add(item.index())
                                    .saturating_add(1)
                            };
                            let blocked = move || {
                                read(&afford).is_some_and(|limit| usize::try_from(limit).unwrap_or(usize::MAX) < slot())
                            };
                            let blocked = std::rc::Rc::new(blocked);
                            let tint = blocked.clone();
                            let words = blocked.clone();
                            button("batch-stepper-frame", move || {
                                item.with_item(|f| {
                                    if words() {
                                        format!("Image {} · Not covered by balance", slot())
                                    } else if f.0.planned {
                                        format!("Make {} images", slot())
                                    } else if f.0.status == StudioStatus::Ready {
                                        f.0.alt.clone()
                                    } else {
                                        format!("Image {} · {}", slot(), f.0.status.label())
                                    }
                                })
                            })
                            .flex_direction(FlexDirection::Column)
                            .background(move || tint().then(|| c.get().status.amber.bg))
                            .aria_pressed(move || checked(selected.get().flatten().as_ref() == Some(&item.key())))
                            .disabled(move || disabled.get() || blocked())
                            .on_click(move |_| {
                                item.with_item(|f| {
                                    if f.0.planned {
                                        count.set(u32::try_from(slot()).unwrap_or(u32::MAX));
                                    } else if f.0.status == StudioStatus::Ready {
                                        selected.set(Some(f.0.id.clone()));
                                    } else if f.0.status == StudioStatus::Failed {
                                        if let Some(retry) = &retry {
                                            retry.call(f.0.id.clone());
                                        }
                                    }
                                })
                            })
                            .child(show(
                                move || item.with_item(|f| f.0.src.is_some()),
                                move || {
                                    col(0.0)
                                        .width({
                                            let aspect = aspect.clone();
                                            move || read(&aspect).width()
                                        })
                                        .child(picture(
                                            move || item.with_item(|f| f.0.src.clone()),
                                            move || item.with_item(|f| f.0.alt.clone()),
                                            64.0,
                                        ))
                                },
                            ))
                        },
                    ))
                },
            )))
    })
    .into_element()
}
