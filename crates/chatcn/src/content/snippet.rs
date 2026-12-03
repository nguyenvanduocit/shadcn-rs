//! Snippet: a one-line command to copy, alone or under tabs (`pnpm`, `npm`, `yarn`, `bun`). The prompt prefix
//! (`$` by default) is drawn quietly, hidden from the reader and left out of the copy. A long command scrolls
//! sideways inside its line, never wraps.
//!
//! Snippets that share a `storage_key` share their tab: picking `bun` in one picks it in every snippet with that
//! key under the same [`SnippetChoices`] (an app provides one; without it each snippet keeps its own choice).

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, Role, Signal, div, text_bound};

use crate::content::code_block::copy_button;
use crate::hooks::copy::use_copy;
use crate::theme::use_chatcn;

/// One tab of a snippet.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SnippetTab {
    /// The tab's label: `pnpm`.
    pub label: String,
    /// Its command.
    pub code: String,
}

impl SnippetTab {
    /// A tab labelled `label` holding `code`.
    #[must_use]
    pub fn new(label: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            code: code.into(),
        }
    }
}

/// The install command `pnpm add <package>` and its npm, yarn and bun twins, as tabs.
#[must_use]
pub fn package_manager_tabs(package: &str) -> Vec<SnippetTab> {
    vec![
        SnippetTab::new("pnpm", format!("pnpm add {package}")),
        SnippetTab::new("npm", format!("npm install {package}")),
        SnippetTab::new("yarn", format!("yarn add {package}")),
        SnippetTab::new("bun", format!("bun add {package}")),
    ]
}

/// The tab chosen per storage key, shared by every snippet below where it is provided.
#[derive(Clone, Copy)]
pub struct SnippetChoices(Signal<BTreeMap<String, String>>);

impl SnippetChoices {
    /// Provide a shared choice registry to this component and below (or the whole app, outside one).
    pub fn provide() -> Self {
        let me = Self(Signal::new(BTreeMap::new()));
        gui::component::provide(me);
        me
    }

    /// The tab chosen for `key`, if any (tracked).
    #[must_use]
    pub fn get(self, key: &str) -> Option<String> {
        self.0.with(|m| m.get(key).cloned())
    }

    /// Choose `label` for `key`.
    pub fn set(self, key: &str, label: String) {
        self.0.update(|m| {
            m.insert(key.to_owned(), label);
        });
    }
}

/// What a snippet shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct SnippetProps {
    /// The command, when there are no tabs.
    pub code: Value<String>,
    /// Tabs, each with its own command; when not empty they replace `code`.
    pub tabs: Value<Vec<SnippetTab>>,
    /// The prompt drawn before the command; `$` by default, never copied.
    pub prefix: Value<Option<String>>,
    /// Snippets with the same key share their chosen tab (see [`SnippetChoices`]).
    pub storage_key: Option<String>,
    /// Hears every copy with the text copied.
    pub on_copy: Option<Callback<String>>,
}

impl Default for SnippetProps {
    fn default() -> Self {
        Self {
            code: Value::Fixed(String::new()),
            tabs: Value::Fixed(Vec::new()),
            prefix: Value::Fixed(Some("$".to_owned())),
            storage_key: None,
            on_copy: None,
        }
    }
}

impl SnippetProps {
    setters!(storage_key: Option<String>, on_copy: Option<Callback<String>>);
    value_setters!(
        /// Set [`code`](Self::code): a value or a closure.
        code: String,
        /// Set [`tabs`](Self::tabs): a value or a closure.
        tabs: Vec<SnippetTab>,
        /// Set [`prefix`](Self::prefix): a value or a closure.
        prefix: Option<String>,
    );
}

/// A snippet.
#[must_use]
pub fn snippet(props: SnippetProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let SnippetProps {
            code,
            tabs,
            prefix,
            storage_key,
            on_copy,
        } = props;
        let shared = storage_key.and_then(|key| gui::component::use_context::<SnippetChoices>().map(|s| (s, key)));
        let local: Signal<Option<String>> = Signal::new(None);
        let tabs = gui::Computed::new(move || crate::read(&tabs));
        let chosen = {
            let shared = shared.clone();
            gui::Computed::new(move || {
                let wanted = match &shared {
                    Some((s, key)) => s.get(key),
                    None => local.get(),
                };
                tabs.with(|t| {
                    wanted
                        .filter(|w| t.iter().any(|tab| &tab.label == w))
                        .or_else(|| t.first().map(|tab| tab.label.clone()))
                })
            })
        };
        let command = gui::Computed::new(move || {
            let label = chosen.get();
            tabs.with(|t| match t.iter().find(|tab| Some(&tab.label) == label.as_ref()) {
                Some(tab) => tab.code.clone(),
                None => crate::read(&code),
            })
        });
        let pick = move |v: String| match &shared {
            Some((s, key)) => s.set(key, v),
            None => local.set(Some(v)),
        };
        let bind = Bind::value(move || chosen.get().unwrap_or_default()).on_change(pick);
        let list = dynamic_view(
            move || tabs.with(|t| t.iter().map(|tab| tab.label.clone()).collect::<Vec<_>>()),
            move |labels: &Vec<String>| {
                if labels.is_empty() {
                    return div().into_element();
                }
                let labels = labels.clone();
                let bind = bind.clone();
                div()
                    .named("snippet-tabs")
                    .padding_x(6.0)
                    .padding_top(6.0)
                    .child(shadcn::tabs(bind, move |cx| {
                        let labels = labels.clone();
                        vec![cx.list_each(
                            move || labels.clone(),
                            String::clone,
                            |l, row| {
                                let label = row.key();
                                l.trigger(label.clone(), label)
                            },
                        )]
                    }))
                    .into_element()
            },
        );
        let copier = use_copy();
        let copy = copy_button(c, copier, move || {
            let text = command.get_untracked();
            if let Some(f) = &on_copy {
                f.call(text.clone());
            }
            text
        })
        .named("snippet-copy");
        div()
            .named("snippet")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .child(list)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .padding_left(12.0)
                    .padding_right(6.0)
                    .height(40.0)
                    .child(
                        div()
                            .named("snippet-scroll")
                            .role(Role::ScrollView)
                            .focusable()
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .overflow_x(Overflow::Scroll)
                            .overflow_y(Overflow::Hidden)
                            .display(Display::Flex)
                            .gap(8.0)
                            .font_family(move || c.mono())
                            .text_size(13.0)
                            .child(
                                text_bound(move || crate::read(&prefix).unwrap_or_default())
                                    .named("snippet-prefix")
                                    .aria_hidden(true)
                                    .nowrap(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || command.get())
                                    .named("snippet-code")
                                    .nowrap(true)
                                    .text_color(move || c.get().fg),
                            ),
                    )
                    .child(copy),
            )
    })
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_manager_tabs_name_each_install() {
        let tabs = package_manager_tabs("chatcn");
        assert_eq!(
            tabs.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
            ["pnpm", "npm", "yarn", "bun"]
        );
        assert_eq!(tabs.get(1).map(|t| t.code.as_str()), Some("npm install chatcn"));
    }
}
