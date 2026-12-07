//! A chat title with inline editing and chat actions.

use super::shell_parts::{action, col, control, row};
use super::shell_parts::{handler, reactive};
use crate::read;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element, IntoElement};
use gui::{Key, NamedKey, Signal, TextField};

/// Configuration for chat header.
#[non_exhaustive]
#[derive(Clone)]
pub struct ChatHeaderProps {
    /// Current title.
    pub title: Value<String>,
    /// Title used for an unnamed chat.
    pub placeholder: Value<String>,
    /// Reports a committed rename.
    pub on_title_change: Option<Callback<String>>,
    /// Override edit availability.
    pub editable: Value<Option<bool>>,
    /// Model control for wider screens.
    pub model: Option<Element>,
    /// Display the temporary-chat badge.
    pub temporary: Value<bool>,
    /// Temporary-chat explanation.
    pub temporary_description: Value<String>,
    /// Request sharing.
    pub on_share: Option<Callback<()>>,
    /// Additional menu.
    pub menu: Option<Element>,
    /// Extra actions.
    pub actions: Option<Element>,
    /// Override responsive toggle visibility.
    pub sidebar_toggle: Value<Option<bool>>,
    /// Request toggling the sidebar.
    pub on_sidebar_toggle: Option<Callback<()>>,
    /// Start a new chat.
    pub on_new_chat: Option<Callback<()>>,
    /// Show the bottom hairline.
    pub bordered: Value<bool>,
}

impl Default for ChatHeaderProps {
    fn default() -> Self {
        Self {
            title: Value::Fixed(String::new()),
            placeholder: Value::Fixed("New chat".into()),
            on_title_change: None,
            editable: Value::Fixed(None),
            model: None,
            temporary: Value::Fixed(false),
            temporary_description: Value::Fixed("This chat is not saved.".into()),
            on_share: None,
            menu: None,
            actions: None,
            sidebar_toggle: Value::Fixed(None),
            on_sidebar_toggle: None,
            on_new_chat: None,
            bordered: Value::Fixed(false),
        }
    }
}

impl ChatHeaderProps {
    setters!(model: Option<Element>, menu: Option<Element>, actions: Option<Element>);
    reactive!(title: String, placeholder: String, editable: Option<bool>, temporary: bool, temporary_description: String, sidebar_toggle: Option<bool>, bordered: bool);
    handler!(on_title_change: String, on_share: (), on_sidebar_toggle: (), on_new_chat: ());
}

/// A chat title with inline editing and chat actions.
pub fn chat_header(props: ChatHeaderProps) -> Element {
    component(move || {
        let title = props.title;
        let words = move || {
            let title = read(&title);
            if title.is_empty() {
                read(&props.placeholder)
            } else {
                title
            }
        };
        let renaming = Signal::new(false);
        let field = TextField::new("");
        let begin = words.clone();
        let change = props.on_title_change;
        let has_change = change.is_some();
        let editable = move || read(&props.editable).unwrap_or(has_change);
        let model = props.model;
        let toggle = props.on_sidebar_toggle;
        let has_toggle = toggle.is_some();
        let narrow = || gui::environment::window_size().is_some_and(|(w, _)| w < 640.0);
        let c = crate::use_chatcn();
        row(4.0)
            .named("chat-header")
            .min_height(48.0)
            .padding_x(12.0)
            .align_items(Align::Center)
            .border_bottom(move || if read(&props.bordered) { 1.0 } else { 0.0 })
            .border_color(move || c.get().border)
            .child(show(
                move || read(&props.sidebar_toggle).unwrap_or(narrow()) && has_toggle,
                {
                    move || {
                        let toggle = toggle.clone();
                        action("chat-header-sidebar", "Sidebar", move || {
                            if let Some(f) = &toggle {
                                f.call(());
                            }
                        })
                    }
                },
            ))
            .children(props.on_new_chat.into_iter().map(|f| {
                action("chat-header-new", "New chat", move || {
                    f.call(());
                })
            }))
            .child(
                col(0.0)
                    .flex_grow(1.0)
                    .child(show(
                        move || !renaming.get(),
                        move || {
                            let editable = editable.clone();
                            control("chat-header-title", words.clone())
                                .disabled(move || !editable())
                                .on_click({
                                    let begin = begin.clone();
                                    move |_| {
                                        field.set_text(begin());
                                        renaming.set(true);
                                        field.focus.focus();
                                    }
                                })
                        },
                    ))
                    .child(show(
                        move || renaming.get(),
                        move || {
                            let change = change.clone();
                            col(0.0)
                                .on_key_down(move |event| match event.key {
                                    Key::Named(NamedKey::Escape) => {
                                        renaming.set(false);
                                        true
                                    }
                                    Key::Named(NamedKey::Enter)
                                        if field.edit.with_untracked(|e| e.preedit().is_none()) =>
                                    {
                                        if let Some(f) = &change {
                                            f.call(field.text());
                                        }
                                        renaming.set(false);
                                        true
                                    }
                                    _ => false,
                                })
                                .child(shadcn::input().field(field).named("chat-header-title-field"))
                        },
                    )),
            )
            .child(show(move || !narrow(), move || col(0.0).children(model.clone())))
            .child(show(
                move || read(&props.temporary),
                move || {
                    let description = props.temporary_description.clone();
                    control("chat-header-temporary", || "Temporary".into()).aria_description(move || read(&description))
                },
            ))
            .children(props.actions)
            .children(props.on_share.into_iter().map(|f| {
                action("chat-header-share", "Share", move || {
                    f.call(());
                })
            }))
            .children(props.menu)
    })
    .into_element()
}
