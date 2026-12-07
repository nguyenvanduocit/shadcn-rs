//! A touch-sized navigation bar with keyboard selection.

use super::shell_parts::{adjacent, control, row};
use super::shell_parts::{binding, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{FocusHandle, Role, text_bound};

/// One destination in the mobile navigation bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobileTab {
    /// Stable destination id.
    pub id: String,
    /// Visible destination label.
    pub label: String,
    /// Unread count.
    pub badge: Option<u32>,
}
/// Configuration for mobile tab bar.
#[non_exhaustive]
#[derive(Clone)]
pub struct MobileTabBarProps {
    /// Tabs in reading order.
    pub tabs: Value<Vec<MobileTab>>,
    /// Selected tab id.
    pub value: Bind<String>,
    /// Landmark name.
    pub label: Value<String>,
}

impl Default for MobileTabBarProps {
    fn default() -> Self {
        Self {
            tabs: Value::Fixed(Vec::new()),
            value: Bind::default_value(String::new()),
            label: Value::Fixed("Navigation".into()),
        }
    }
}

impl MobileTabBarProps {
    reactive!(tabs: Vec<MobileTab>, label: String);
    binding!(value, String, value_model, default_value, on_value_change);
}

/// A touch-sized navigation bar with keyboard selection.
pub fn mobile_tab_bar(props: MobileTabBarProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let tabs = props.tabs;
        let keys = tabs.clone();
        let c = crate::use_chatcn();
        let selected = move |id: &str| {
            model
                .with(|s| {
                    if s.is_empty() {
                        read(&keys).first().is_some_and(|tab| tab.id == id)
                    } else {
                        s == id
                    }
                })
                .unwrap_or_default()
        };
        let selected = std::rc::Rc::new(selected);
        let keyboard = tabs.clone();
        row(4.0)
            .named("mobile-tab-bar")
            .role(Role::Navigation)
            .aria_label(move || Some(read(&props.label)))
            .padding(4.0)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().surface)
            .child(row(4.0).role(Role::TabList).flex_grow(1.0).child(each(
                move || read(&tabs),
                |t| t.id.clone(),
                move |item| {
                    let focus = FocusHandle::new();
                    let current = selected.clone();
                    let keys = keyboard.clone();
                    let _focus = gui::watch(
                        {
                            let current = selected.clone();
                            move || item.with_item(|t| current(&t.id))
                        },
                        move |selected, _| {
                            if *selected {
                                focus.focus();
                            }
                        },
                    );
                    let for_key = selected.clone();
                    control("mobile-tab-bar-tab", move || item.with_item(|t| t.label.clone()))
                        .role(Role::Tab)
                        .aria_label(move || {
                            Some(item.with_item(|tab| match tab.badge {
                                Some(count) => format!("{}, {count} new", tab.label),
                                None => tab.label.clone(),
                            }))
                        })
                        .min_height(48.0)
                        .flex_grow(1.0)
                        .track_focus(focus)
                        .tab_stop(move || item.with_item(|t| current(&t.id)))
                        .aria_selected({
                            let current = selected.clone();
                            move || Some(item.with_item(|t| current(&t.id)))
                        })
                        .background({
                            let current = selected.clone();
                            move || item.with_item(|t| current(&t.id)).then(|| c.get().inset)
                        })
                        .on_click(move |_| model.set(item.with_item(|t| t.id.clone())))
                        .on_key_down(move |event| {
                            if let Some(tab) = adjacent(&read(&keys), |t| for_key(&t.id), &event.key) {
                                model.set(tab.id.clone());
                                true
                            } else {
                                false
                            }
                        })
                        .child(show(
                            move || item.with_item(|t| t.badge.is_some()),
                            move || {
                                text_bound(move || {
                                    item.with_item(|t| t.badge.map(|n| n.to_string()).unwrap_or_default())
                                })
                                .aria_hidden(true)
                                .text_size(11.0)
                                .text_color(move || c.get().fg_muted)
                            },
                        ))
                },
            )))
    })
    .into_element()
}
