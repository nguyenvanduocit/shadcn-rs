//! A model and mode chooser in a bottom sheet.

use super::shell_parts::{action, adjacent, col, control, modal, row};
use super::shell_parts::{binding, reactive};
use crate::read;
use gui::component::each;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{Key, NamedKey, Role, Signal, Toggled, text_bound};
use shadcn::SheetSide;

/// A model in the bottom sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetModel {
    /// Model id.
    pub id: String,
    /// Model name.
    pub label: String,
    /// Provider name.
    pub provider: String,
    /// Recommended for the current context.
    pub recommended: bool,
    /// Cannot be picked.
    pub disabled: bool,
}

/// A model mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetMode {
    /// Mode id.
    pub id: String,
    /// Mode name.
    pub label: String,
    /// Additional explanation.
    pub description: Option<String>,
}
/// Configuration for sheet model picker.
#[non_exhaustive]
#[derive(Clone)]
pub struct SheetModelPickerProps {
    /// Available models.
    pub models: Value<Vec<SheetModel>>,
    /// Provider group ordering.
    pub providers: Value<Vec<String>>,
    /// Selected model id.
    pub value: Bind<String>,
    /// Optional modes.
    pub modes: Value<Vec<SheetMode>>,
    /// Selected mode id.
    pub mode: Bind<String>,
    /// Sheet title and empty trigger label.
    pub label: Value<String>,
}

impl Default for SheetModelPickerProps {
    fn default() -> Self {
        Self {
            models: Value::Fixed(Vec::new()),
            providers: Value::Fixed(Vec::new()),
            value: Bind::default_value(String::new()),
            modes: Value::Fixed(Vec::new()),
            mode: Bind::default_value(String::new()),
            label: Value::Fixed("Choose model".into()),
        }
    }
}

impl SheetModelPickerProps {
    reactive!(models: Vec<SheetModel>, providers: Vec<String>, modes: Vec<SheetMode>, label: String);
    binding!(value, String, value_model, default_value, on_value_change);
    binding!(mode, String, mode_model, default_mode, on_mode_change);
}

/// A model and mode chooser in a bottom sheet.
pub fn sheet_model_picker(props: SheetModelPickerProps) -> Element {
    component(move || {
        let value = use_model(props.value);
        let mode = use_model(props.mode);
        let open = use_model(Bind::default_value(false));
        let full = Signal::new(false);
        let c = crate::use_chatcn();
        let models = props.models;
        let title_models = models.clone();
        let label = props.label.clone();
        let modes = props.modes;
        let keys = modes.clone();
        let _closed = gui::watch(
            move || open.get(),
            move |show, _| {
                if *show == Some(false) {
                    full.set(false);
                }
            },
        );
        let sheet = shadcn::sheet(SheetSide::Bottom, text_bound(move || read(&props.label)), move |p| {
            p.named("sheet-model-picker-panel")
                .background(move || c.get().surface)
                .max_height(move || pct(if full.get() { 94.0 } else { 56.0 }))
                .child(
                    action("sheet-model-picker-grabber", "Resize sheet", move || {
                        full.set(!full.get_untracked())
                    })
                    .on_key_down(move |e| match e.key {
                        Key::Named(NamedKey::ArrowUp) => {
                            full.set(true);
                            true
                        }
                        Key::Named(NamedKey::ArrowDown) => {
                            if full.get_untracked() {
                                full.set(false);
                            } else {
                                open.set(false);
                            }
                            true
                        }
                        _ => false,
                    }),
                )
                .child(
                    row(4.0)
                        .padding_x(12.0)
                        .role(Role::RadioGroup)
                        .aria_label("Mode")
                        .child(each(
                            move || read(&modes),
                            |m| m.id.clone(),
                            move |item| {
                                let keys = keys.clone();
                                control("sheet-model-picker-mode", move || item.with_item(|m| m.label.clone()))
                                    .role(Role::RadioButton)
                                    .aria_checked(move || {
                                        Some(if mode.with(|id| item.with_item(|m| &m.id == id)).unwrap_or(false) {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        })
                                    })
                                    .on_click(move |_| mode.set(item.with_item(|m| m.id.clone())))
                                    .on_key_down(move |e| {
                                        if let Some(next) = adjacent(
                                            &read(&keys),
                                            |m| mode.with(|id| &m.id == id).unwrap_or_default(),
                                            &e.key,
                                        ) {
                                            mode.set(next.id.clone());
                                            true
                                        } else {
                                            false
                                        }
                                    })
                            },
                        )),
                )
                .child(col(4.0).padding(12.0).overflow(Overflow::Scroll).child(each(
                    move || {
                        let mut models = read(&models);
                        let providers = read(&props.providers);
                        models.sort_by_key(|m| providers.iter().position(|p| p == &m.provider).unwrap_or(usize::MAX));
                        models
                    },
                    |m| m.id.clone(),
                    move |item| {
                        control("sheet-model-picker-model", move || {
                            item.with_item(|m| {
                                format!(
                                    "{} · {}{}",
                                    m.provider,
                                    m.label,
                                    if m.recommended { " · Recommended" } else { "" }
                                )
                            })
                        })
                        .disabled(move || item.with_item(|m| m.disabled))
                        .aria_selected(move || {
                            Some(value.with(|id| item.with_item(|m| &m.id == id)).unwrap_or_default())
                        })
                        .on_click(move |_| {
                            value.set(item.with_item(|m| m.id.clone()));
                            open.set(false);
                        })
                    },
                )))
        })
        .trigger(control("sheet-model-picker-trigger", move || {
            value
                .get()
                .and_then(|id| read(&title_models).into_iter().find(|m| m.id == id))
                .map_or_else(|| read(&label), |m| m.label)
        }));
        col(0.0).named("sheet-model-picker").child(modal(sheet, open))
    })
    .into_element()
}
