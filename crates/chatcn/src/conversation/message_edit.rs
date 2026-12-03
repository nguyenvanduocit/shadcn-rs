//! Message edit: inline editing of a user message. The field grows with the text up to `max_height`, says how
//! many replies saving will replace, and never saves in the middle of an IME composition.
//!
//! Enter saves (trimmed; unchanged text cancels), Shift Enter is a new line, Escape cancels. The field is focused on
//! open with the caret at the end, the warning is its description, and after Save or Escape focus goes back to what
//! had it when the edit opened. Nothing animates: the field resizes as you type.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Icon, NamedKey, TextField, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, textarea};

use crate::conversation::parts::call;
use crate::theme::use_chatcn;

/// What a message edit starts from and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct MessageEditProps {
    /// The text to start from.
    pub default_value: String,
    /// Replies that saving replaces; the warning shows above 0 (a value or a closure).
    pub replies: Value<usize>,
    /// The grow limit in px; 40% of the window when `None`.
    pub max_height: Option<f32>,
    /// Give focus back to what had it when the edit opened, after Save or Escape.
    pub return_focus: bool,
    /// Called with the trimmed text when it changed.
    pub on_save: Option<Callback<String>>,
    /// Called on Cancel, Escape, or a save of unchanged text.
    pub on_cancel: Option<Callback<()>>,
}

impl Default for MessageEditProps {
    fn default() -> Self {
        Self {
            default_value: String::new(),
            replies: Value::Fixed(0),
            max_height: None,
            return_focus: true,
            on_save: None,
            on_cancel: None,
        }
    }
}

impl MessageEditProps {
    setters!(default_value: String, max_height: Option<f32>, return_focus: bool);

    /// Set [`replies`](Self::replies): a value or a closure.
    #[must_use]
    pub fn replies<M>(mut self, replies: impl IntoValue<usize, M>) -> Self {
        self.replies = replies.into_value();
        self
    }

    /// Set [`on_save`](Self::on_save).
    #[must_use]
    pub fn on_save(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_save = Some(Callback::new(f));
        self
    }

    /// Set [`on_cancel`](Self::on_cancel).
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }
}

/// The warning's words for `n` replies.
#[must_use]
pub fn replaces_label(n: usize) -> String {
    match n {
        1 => "Saving replaces 1 reply".to_owned(),
        n => format!("Saving replaces {n} replies"),
    }
}

/// A message edit: an instance that keeps the draft.
#[must_use]
pub fn message_edit(props: MessageEditProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let MessageEditProps {
            default_value,
            replies,
            max_height,
            return_focus,
            on_save,
            on_cancel,
        } = props;
        let opener: gui::Signal<Option<gui::focus::FocusId>> = gui::Signal::new(None);
        let field = TextField::new(default_value.clone());
        let end = default_value.len();
        // Focus and the caret are live state: read and set once it is mounted, not while it renders. What had
        // focus then (the Edit action that opened it) gets it back.
        gui::on_mounted(move || {
            opener.set(gui::focus::focused());
            field.edit.update(|e| e.place(end, false));
            field.focus.focus();
        });
        let back = move || {
            let to = opener.get_untracked();
            if return_focus && to.is_some() {
                gui::focus::set_focus(to, true);
            }
        };
        let cancel = {
            move || {
                back();
                call(on_cancel.as_ref(), ());
            }
        };
        let save = {
            let cancel = cancel.clone();
            move || {
                let text = field.text().trim().to_owned();
                if text == default_value.trim() || text.is_empty() {
                    cancel();
                } else {
                    back();
                    call(on_save.as_ref(), text);
                }
            }
        };
        let warn_count = replies.clone();
        let described = replies.clone();
        let limit = max_height.unwrap_or_else(|| gui::environment::window_size().map_or(320.0, |(_, h)| h * 0.4));
        let (key_save, key_cancel, button_save, button_cancel) = (save.clone(), cancel.clone(), save, cancel);
        let focus = gui::Interaction::new();
        div()
            .named("message-edit")
            .interaction(focus)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .width(pct(100.0))
            .padding(10.0)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().fill)
            .border(1.0)
            .border_color(move || {
                if focus.focus_within() {
                    c.get().border
                } else {
                    c.get().fill
                }
            })
            .child(
                textarea()
                    .field(field)
                    .named("message-edit-field")
                    .map(move |t| {
                        let described = described.clone();
                        let (key_save, key_cancel) = (key_save.clone(), key_cancel.clone());
                        // On the field itself, so Enter saves before it can reach the field as a newline.
                        t.aria_label("Edit message".to_owned())
                            .aria_description(move || {
                                let n = crate::read(&described);
                                if n > 0 { replaces_label(n) } else { String::new() }
                            })
                            .on_key_down(move |ev| {
                                let composing = field.edit.with(|e| e.preedit().is_some());
                                if ev.is(NamedKey::Enter) && !ev.modifiers.shift && !composing {
                                    key_save();
                                    true
                                } else if ev.is(NamedKey::Escape) && !composing {
                                    key_cancel();
                                    true
                                } else {
                                    false
                                }
                            })
                    })
                    .min_height(24.0)
                    .max_height(limit)
                    .padding_x(6.0)
                    .padding_y(0.0)
                    .border(0.0)
                    .background(None)
                    .text_size(15.0)
                    .line_height(LineHeight::Px(24.0))
                    .text_color(move || c.get().fg),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .align_items(Align::Center)
                    .justify_content(Justify::End)
                    .gap(6.0)
                    .min_height(28.0)
                    .padding_left(6.0)
                    .child(div().flex_grow(1.0).child(show(
                        move || crate::read(&warn_count) > 0,
                        move || {
                            let replies = replies.clone();
                            div()
                                .named("message-edit-warning")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .text_size(12.0)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(icon(Icon::Info))
                                .child(text_bound(move || replaces_label(crate::read(&replies))))
                        },
                    )))
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("message-edit-cancel")
                            .child("Cancel")
                            .on_click(move |_| button_cancel()),
                    )
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("message-edit-save")
                            .child("Save")
                            .on_click(move |_| button_save()),
                    ),
            )
    })
}
