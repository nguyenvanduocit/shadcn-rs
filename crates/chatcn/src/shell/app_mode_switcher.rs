//! A segmented control for changing the app's working mode.

use super::shell_parts::{adjacent, control, row};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::each;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Role, Toggled};

/// One app mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppMode {
    /// Stable id.
    pub id: String,
    /// Spoken and normally visible label.
    pub label: String,
    /// Optional short icon label.
    pub icon: Option<String>,
    /// Additional information.
    pub description: Option<String>,
    /// Exclude this mode from selection.
    pub disabled: bool,
    /// If set, selecting this mode requests access.
    pub locked_reason: Option<String>,
}

/// Segment height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppModeSize {
    /// Compact.
    Sm,
    /// Standard.
    #[default]
    Md,
}
/// Configuration for app mode switcher.
#[non_exhaustive]
#[derive(Clone)]
pub struct AppModeSwitcherProps {
    /// Available modes.
    pub modes: Value<Vec<AppMode>>,
    /// Selected mode id.
    pub value: Bind<String>,
    /// Requested locked mode.
    pub on_locked_select: Option<Callback<String>>,
    /// Freeze mode changes.
    pub disabled: Value<bool>,
    /// Explanation for the disabled control.
    pub disabled_reason: Value<String>,
    /// Segment size.
    pub size: Value<AppModeSize>,
    /// Stretch segments equally.
    pub full_width: Value<bool>,
    /// Use the icon as the segment content.
    pub icon_only: Value<bool>,
    /// Group name.
    pub label: Value<String>,
}

impl Default for AppModeSwitcherProps {
    fn default() -> Self {
        Self {
            modes: Value::Fixed(Vec::new()),
            value: Bind::default_value(String::new()),
            on_locked_select: None,
            disabled: Value::Fixed(false),
            disabled_reason: Value::Fixed(String::new()),
            size: Value::Fixed(AppModeSize::Md),
            full_width: Value::Fixed(false),
            icon_only: Value::Fixed(false),
            label: Value::Fixed("Mode".into()),
        }
    }
}

impl AppModeSwitcherProps {
    reactive!(modes: Vec<AppMode>, disabled: bool, disabled_reason: String, size: AppModeSize, full_width: bool, icon_only: bool, label: String);
    handler!(on_locked_select: String);
    binding!(value, String, value_model, default_value, on_value_change);
}

/// A segmented control for changing the app's working mode.
pub fn app_mode_switcher(props: AppModeSwitcherProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let modes = props.modes;
        let keys = modes.clone();
        let c = crate::use_chatcn();
        let disabled = props.disabled;
        let blocked = props.on_locked_select;
        let size = props.size;
        let full = props.full_width;
        let icons = props.icon_only;
        row(2.0)
            .named("app-mode-switcher")
            .role(Role::RadioGroup)
            .aria_label(move || Some(read(&props.label)))
            .radius(move || c.get().radius.md)
            .background(move || c.get().inset)
            .padding(2.0)
            .child(each(
                move || read(&modes),
                |m| m.id.clone(),
                move |item| {
                    let keys = keys.clone();
                    let disabled = disabled.clone();
                    let frozen = disabled.clone();
                    let blocked = blocked.clone();
                    let size = size.clone();
                    let full = full.clone();
                    let icons = icons.clone();
                    let selected = move || model.with(|id| item.with_item(|m| id == &m.id)).unwrap_or_default();
                    let focus = gui::FocusHandle::new();
                    let _focus = gui::watch(selected, move |on, _| {
                        if *on {
                            focus.focus();
                        }
                    });
                    control("app-mode-switcher-mode", move || {
                        item.with_item(|m| {
                            if read(&icons) {
                                m.icon.clone().unwrap_or_else(|| m.label.clone())
                            } else {
                                m.label.clone()
                            }
                        })
                    })
                    .role(Role::RadioButton)
                    .track_focus(focus)
                    .aria_label(move || Some(item.with_item(|m| m.label.clone())))
                    .aria_checked(move || Some(if selected() { Toggled::True } else { Toggled::False }))
                    .background(move || selected().then(|| c.get().card))
                    .height(move || if read(&size) == AppModeSize::Sm { 24.0 } else { 28.0 })
                    .flex_grow(move || if read(&full) { 1.0 } else { 0.0 })
                    .disabled(move || read(&disabled) || item.with_item(|m| m.disabled))
                    .on_click(move |_| {
                        item.with_item(|m| {
                            if let Some(reason) = &m.locked_reason
                                && !reason.is_empty()
                            {
                                if let Some(callback) = &blocked {
                                    callback.call(m.id.clone());
                                }
                                return;
                            }
                            model.set(m.id.clone());
                        })
                    })
                    .on_key_down(move |event| {
                        if read(&frozen) {
                            return false;
                        }
                        let choices: Vec<_> = read(&keys)
                            .into_iter()
                            .filter(|m| !m.disabled && m.locked_reason.is_none())
                            .collect();
                        if let Some(next) = adjacent(
                            &choices,
                            |m| model.with(|id| id == &m.id).unwrap_or_default(),
                            &event.key,
                        ) {
                            model.set(next.id.clone());
                            true
                        } else {
                            false
                        }
                    })
                },
            ))
            .aria_description(move || read(&props.disabled_reason))
    })
    .into_element()
}
