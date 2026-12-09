//! Rubber tabs interaction.

use super::run_check::{column, phase};
use super::swipe_reply::MicrointeractionContent;
use gui::component::dynamic_view;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Signal, div};
use gui::{Computed, Element};
use std::time::Duration;

/// Stable tab identity and description.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RubberTabsItem {
    /// Selection key.
    pub value: String,
    /// Trigger name.
    pub label: String,
    /// Retained panel.
    pub content: Option<MicrointeractionContent>,
}
impl RubberTabsItem {
    /// Build a tab and its panel.
    pub fn new(value: impl Into<String>, label: impl Into<String>, content: impl IntoElement) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            content: Some(MicrointeractionContent::new(content)),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RubberTabsProps {
    /// tabs setting.
    pub tabs: Vec<RubberTabsItem>,
    /// value setting.
    pub value: Option<String>,
    /// default value setting.
    pub default_value: Option<String>,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<String>>,
    /// panel height setting.
    pub panel_height: Option<f32>,
}
impl Default for RubberTabsProps {
    fn default() -> Self {
        Self {
            tabs: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            panel_height: Default::default(),
        }
    }
}
impl RubberTabsProps {
    setters!(tabs: Vec<RubberTabsItem>, value: Option<String>, default_value: Option<String>, panel_height: Option<f32>);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the rubber tabs.
pub fn rubber_tabs<M>(props: impl IntoValue<RubberTabsProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value.clone())));
        let ids = move || p.with(|p| p.tabs.iter().map(|tab| tab.value.clone()).collect::<Vec<_>>());
        let current = move || {
            p.with(|p| {
                p.value
                    .clone()
                    .or_else(|| own.get())
                    .filter(|id| p.tabs.iter().any(|tab| tab.value == *id))
                    .or_else(|| p.tabs.first().map(|tab| tab.value.clone()))
            })
        };
        let change = move |value: Option<String>| {
            let Some(value) = value else {
                return;
            };
            if !ids().contains(&value) || current().as_ref() == Some(&value) {
                return;
            }
            if source.now(|p| p.value.is_none()) {
                own.set(Some(value.clone()));
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(value);
            }
        };
        let index = move || current().and_then(|id| ids().iter().position(|k| *k == id));
        let previous = Signal::new(None::<usize>);
        let _old = gui::watch(index, move |_, old| previous.set(*old));
        let (phase, tick) = phase(index, Duration::from_millis(420), |a, b| a.is_some() && b.is_some());
        let edge = move |first: bool| {
            let target = crate::generative_ui::parts::fcount(index().unwrap_or_default()) * 112.0;
            if crate::motion::reduced() {
                return target;
            }
            let Some(began) = phase.get() else {
                return target;
            };
            let prior = crate::generative_ui::parts::fcount(previous.get().unwrap_or_default()) * 112.0;
            let speed = if (target >= prior) == first { 0.22 } else { 0.42 };
            prior
                + (target - prior)
                    * crate::motion::EASE_OUT.at((tick.get().saturating_sub(began).as_secs_f32() / speed).min(1.0))
        };
        column()
            .named("rubber-tabs")
            .child(dynamic_view(ids, move |tab_ids| {
                let tab_ids = tab_ids.clone();
                let triggers = tab_ids.clone();
                let tabs = shadcn::tabs(Bind::value(current).on_change(change), move |cx| {
                    let mut parts = vec![cx.list(|list| {
                        triggers
                            .iter()
                            .cloned()
                            .map(|id| {
                                let key = id.clone();
                                list.trigger(id, move || {
                                    p.with(|p| {
                                        p.tabs
                                            .iter()
                                            .find(|t| t.value == key)
                                            .map_or_else(String::new, |t| t.label.clone())
                                    })
                                })
                                .width(112.0)
                            })
                            .collect()
                    })];
                    for id in &tab_ids {
                        let key = id.clone();
                        parts.push(
                            cx.content(id.clone())
                                .child(
                                    div()
                                        .min_height(move || p.with(|p| p.panel_height.unwrap_or(0.0).max(0.0)))
                                        .child(dynamic_view(
                                            move || {
                                                p.with(|p| {
                                                    p.tabs
                                                        .iter()
                                                        .find(|t| t.value == key)
                                                        .and_then(|tab| tab.content.clone())
                                                })
                                            },
                                            |content| content.as_ref().map(MicrointeractionContent::render),
                                        )),
                                )
                                .finish(),
                        );
                    }
                    parts
                })
                .keep_mounted(true);
                div().position(Position::Relative).child(tabs).child(
                    div()
                        .position(Position::Absolute)
                        .top(33.0)
                        .left(move || edge(false) + 8.0)
                        .width(move || (96.0 + edge(true) - edge(false)).max(8.0))
                        .height(3.0)
                        .radius(1.5)
                        .background(move || c.get().accent)
                        .inert(true)
                        .aria_hidden(true),
                )
            }))
            .into_element()
    })
    .into_element()
}
