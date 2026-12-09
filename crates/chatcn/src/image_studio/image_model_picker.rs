//! Pick an image model or compare a pair of models.

use super::studio_parts::{action, button, card, checked, col, picture, row, step_index};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, NamedKey, Role, Signal, text, text_bound};

/// Image model catalog entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioImageModel {
    /// Stable model id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Credits per output.
    pub credits: u32,
    /// Approximate seconds for one output.
    pub speed_seconds: u16,
    /// Qualitative score from one to five.
    pub quality: u8,
    /// Decoded examples.
    pub samples: Vec<gui::ImageSource>,
    /// Badge text.
    pub badge: Option<String>,
    /// Plan lock or unavailable.
    pub disabled: bool,
    /// Explanation for the lock.
    pub disabled_reason: Option<String>,
}
/// Layout of model choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageModelLayout {
    /// Multiple columns.
    #[default]
    Grid,
    /// One column.
    List,
    /// Toggleable body and trigger.
    Popover,
}
/// Configuration for image model picker.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageModelPickerProps {
    /// Models in display order.
    pub models: Value<Vec<StudioImageModel>>,
    /// Selected model id.
    pub value: Bind<String>,
    /// Grid, list or popover.
    pub layout: Value<ImageModelLayout>,
    /// Enable model comparison.
    pub comparable: Value<Option<bool>>,
    /// Up to two model comparison ids.
    pub compare: Bind<Vec<String>>,
    /// Upgrade a locked model.
    pub on_upgrade: Option<Callback<StudioImageModel>>,
    /// Model list pending.
    pub loading: Value<bool>,
    /// Lock the picker.
    pub disabled: Value<bool>,
    /// Grid columns.
    pub columns: Value<usize>,
    /// Picker name.
    pub label: Value<String>,
    /// Mirror movement.
    pub rtl: Value<bool>,
}

impl Default for ImageModelPickerProps {
    fn default() -> Self {
        Self {
            models: Value::Fixed(Vec::new()),
            value: Bind::default_value(String::new()),
            layout: Value::Fixed(ImageModelLayout::Grid),
            comparable: Value::Fixed(None),
            compare: Bind::default_value(Vec::new()),
            on_upgrade: None,
            loading: Value::Fixed(false),
            disabled: Value::Fixed(false),
            columns: Value::Fixed(3),
            label: Value::Fixed("Image model".into()),
            rtl: Value::Fixed(false),
        }
    }
}

impl ImageModelPickerProps {
    reactive!(models: Vec<StudioImageModel>, layout: ImageModelLayout, comparable: Option<bool>, loading: bool, disabled: bool, columns: usize, label: String, rtl: bool);
    handler!(on_upgrade: StudioImageModel);
    binding!(value, String, value_model, default_value, on_value_change);
    binding!(compare, Vec<String>, compare_model, default_compare, on_compare_change);
}

/// Pick an image model or compare a pair of models.
pub fn image_model_picker(props: ImageModelPickerProps) -> Element {
    component(move || {
        let models = Computed::new(move || read(&props.models));
        let selected = use_model(props.value);
        let compare = use_model(props.compare);
        let loading = Computed::new(move || read(&props.loading));
        let disabled = Computed::new(move || read(&props.disabled));
        let layout = Computed::new(move || read(&props.layout));
        let comparable =
            Computed::new(move || read(&props.comparable).unwrap_or(layout.get() == ImageModelLayout::Grid));
        let count = Computed::new(move || {
            if layout.get() == ImageModelLayout::Grid {
                read(&props.columns).clamp(1, 8)
            } else {
                1
            }
        });
        let focused = Signal::new(String::new());
        let expanded = Signal::new(false);
        let c = crate::use_chatcn();
        let upgrade = props.on_upgrade;
        let picked = move || selected.get().unwrap_or_default();
        let body = col(6.0)
            .named("image-model-picker-options")
            .role(Role::RadioGroup)
            .aria_label("Image models")
            .on_key_down(move |event| {
                if disabled.get() {
                    return false;
                }
                let ready = models.with(|all| {
                    all.iter()
                        .filter(|m| !m.disabled)
                        .map(|m| m.id.clone())
                        .collect::<Vec<_>>()
                });
                let at = ready.iter().position(|id| id == &picked()).unwrap_or(0);
                let step = count.get();
                let next = match event.key {
                    Key::Named(NamedKey::ArrowUp) => Some(at.saturating_sub(step)),
                    Key::Named(NamedKey::ArrowDown) => Some(at.saturating_add(step).min(ready.len().saturating_sub(1))),
                    Key::Named(NamedKey::ArrowLeft) if read(&props.rtl) => {
                        Some(at.saturating_add(1).min(ready.len().saturating_sub(1)))
                    }
                    Key::Named(NamedKey::ArrowRight) if read(&props.rtl) => Some(at.saturating_sub(1)),
                    _ => step_index(at, ready.len(), event),
                };
                if let Some(id) = next.and_then(|i| ready.get(i)) {
                    selected.set(id.clone());
                    focused.set(id.clone());
                    true
                } else {
                    false
                }
            })
            .child(show(
                move || loading.get(),
                || text("Loading models…").role(Role::Status),
            ))
            .child(show(
                move || !loading.get() && models.with(Vec::is_empty),
                || text("No image models available"),
            ))
            .child(show(
                move || !loading.get(),
                move || {
                    let upgrade = upgrade.clone();
                    col(6.0).child(each(
                        move || {
                            models.with(|all| {
                                all.chunks(count.get())
                                    .map(|row| row.iter().map(|m| m.id.clone()).collect::<Vec<_>>())
                                    .enumerate()
                                    .collect()
                            })
                        },
                        |(row, _)| *row,
                        move |line| {
                            let upgrade = upgrade.clone();
                            row(6.0).child(each(
                                move || line.with_item(|(_, ids)| ids.clone()),
                                Clone::clone,
                                move |item| {
                                    let id = item.key();
                                    let click = id.clone();
                                    let requested = id.clone();
                                    let data = Computed::new(move || {
                                        models
                                            .with(|all| all.iter().find(|m| m.id == id).cloned())
                                            .unwrap_or_default()
                                    });
                                    let focus = FocusHandle::new();
                                    let _focus = gui::watch(
                                        move || focused.with(|id| id == &requested),
                                        move |on, _| {
                                            if *on {
                                                focus.focus();
                                            }
                                        },
                                    );
                                    let upgrade = upgrade.clone();
                                    col(4.0)
                                        .flex_grow(1.0)
                                        .border(1.0)
                                        .radius(move || c.get().radius.md)
                                        .border_color(move || {
                                            if data.with(|m| m.id == picked()) {
                                                c.get().accent
                                            } else {
                                                c.get().border
                                            }
                                        })
                                        .child(
                                            button("image-model-picker-model", move || {
                                                data.with(|m| format!("{} · {} credits", m.name, m.credits))
                                            })
                                            .role(Role::RadioButton)
                                            .track_focus(focus)
                                            .tab_stop(move || {
                                                let active = picked();
                                                if active.is_empty() {
                                                    models.with(|all| {
                                                        all.iter()
                                                            .find(|m| !m.disabled)
                                                            .is_some_and(|first| data.with(|m| m.id == first.id))
                                                    })
                                                } else {
                                                    data.with(|m| m.id == active)
                                                }
                                            })
                                            .aria_checked(move || checked(data.with(|m| m.id == picked())))
                                            .aria_description(move || {
                                                data.with(|m| {
                                                    format!(
                                                        "{} s per image, quality {} of 5 · {}",
                                                        m.speed_seconds,
                                                        m.quality,
                                                        m.disabled_reason.as_deref().unwrap_or_default()
                                                    )
                                                })
                                            })
                                            .disabled(move || disabled.get() || data.with(|m| m.disabled))
                                            .on_click(move |_| {
                                                selected.set(click.clone());
                                                expanded.set(false);
                                            }),
                                        )
                                        .child(show(
                                            move || data.with(|m| !m.samples.is_empty()),
                                            move || {
                                                picture(
                                                    move || data.with(|m| m.samples.first().cloned()),
                                                    move || data.with(|m| format!("{} sample output", m.name)),
                                                    86.0,
                                                )
                                            },
                                        ))
                                        .child(
                                            text_bound(move || data.with(|m| m.badge.clone().unwrap_or_default()))
                                                .text_color(move || c.get().fg_muted),
                                        )
                                        .child(show(
                                            move || data.with(|m| m.disabled),
                                            move || {
                                                let upgrade = upgrade.clone();
                                                col(4.0)
                                                    .child(text_bound(move || {
                                                        data.with(|m| {
                                                            m.disabled_reason
                                                                .clone()
                                                                .unwrap_or_else(|| "Unavailable".into())
                                                        })
                                                    }))
                                                    .children(upgrade.into_iter().map(|f| {
                                                        action("image-model-picker-upgrade", "Upgrade", move || {
                                                            f.call(data.get_untracked());
                                                        })
                                                    }))
                                            },
                                        ))
                                        .child(show(
                                            move || comparable.get(),
                                            move || {
                                                action("image-model-picker-compare", "Compare", move || {
                                                    let id = data.with_untracked(|m| m.id.clone());
                                                    compare.update(|ids| {
                                                        if ids.contains(&id) {
                                                            ids.retain(|old| old != &id);
                                                        } else if ids.len() < 2 {
                                                            ids.push(id);
                                                        }
                                                    });
                                                })
                                                .aria_pressed(move || {
                                                    checked(
                                                        compare
                                                            .with(|ids| data.with(|m| ids.contains(&m.id)))
                                                            .unwrap_or_default(),
                                                    )
                                                })
                                                .disabled(move || {
                                                    disabled.get()
                                                        || compare
                                                            .with(|ids| {
                                                                ids.len() >= 2 && !data.with(|m| ids.contains(&m.id))
                                                            })
                                                            .unwrap_or_default()
                                                })
                                            },
                                        ))
                                },
                            ))
                        },
                    ))
                },
            ))
            .child(show(
                move || comparable.get() && compare.with(Vec::len) == Some(2),
                move || {
                    text_bound(move || {
                        models.with(|all| {
                            let ids = compare.get().unwrap_or_default();
                            all.iter()
                                .filter(|m| ids.contains(&m.id))
                                .map(|m| {
                                    format!(
                                        "{} · {} s · {}/5 · {} credits",
                                        m.name, m.speed_seconds, m.quality, m.credits
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("  |  ")
                        })
                    })
                    .role(Role::Status)
                },
            ));
        card()
            .named("image-model-picker")
            .aria_label(move || Some(read(&props.label)))
            .child(show(
                move || layout.get() == ImageModelLayout::Popover,
                move || {
                    button("image-model-picker-trigger", move || {
                        models
                            .with(|all| all.iter().find(|m| m.id == picked()).map(|m| m.name.clone()))
                            .unwrap_or_else(|| "Choose model".into())
                    })
                    .aria_expanded(move || Some(expanded.get()))
                    .disabled(move || disabled.get())
                    .on_click(move |_| expanded.set(!expanded.get_untracked()))
                },
            ))
            .child(show(
                move || layout.get() != ImageModelLayout::Popover || expanded.get(),
                move || body.clone(),
            ))
    })
    .into_element()
}
