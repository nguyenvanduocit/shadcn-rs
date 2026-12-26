//! Tags input (`ui/tags-input`): a list of tags and a field that adds them.
//!
//! The behaviour is `primitives::tags_input`'s: Enter (or the `,`
//! delimiter) adds the typed text, trimmed, as a tag (a duplicate is
//! refused and stays typed), the keys select and remove tags from the
//! field's start, the delete button on a tag removes it, and a click
//! anywhere in the box focuses its field. The root keeps the tags, its own
//! (`default_value`) or the caller's (`model`, `v-model`); this module draws
//! it.

use crate::focus::StateLook;
use crate::form::Prop;
use gui::component::{Row, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Color, Div, Element, Icon, KeyEvent, Model, TextField, div, icon, text_input};
use primitives::Availability;
use primitives::listbox::Bound;
pub use primitives::tags_input::Delimiter;
use primitives::tags_input::{TagsConfig, TagsInput};
use std::rc::Rc;

/// Configures the committed tag list, draft text and gestures that turn text into tags.
#[derive(Clone)]
pub struct TagsInputRoot {
    tags: Bind<Vec<String>>,
    text: Bind<String>,
    field: TagsInputInput,
    suffix: Option<Element>,
    root: Div,
    item: Rc<dyn Fn(TagParts) -> Div>,
    invalid: Prop<bool>,
    disabled: Prop<bool>,
    delimiter: Prop<Delimiter>,
    max: Prop<usize>,
    add_on_enter: Prop<bool>,
    add_on_tab: Prop<bool>,
    add_on_paste: Prop<bool>,
    add_on_blur: Prop<bool>,
    duplicate: Prop<bool>,
}

/// A wrapping list of keyed tags and the draft field used to add them.
pub fn tags_input(field: TagsInputInput) -> TagsInputRoot {
    let t = crate::use_theme();
    let root = div()
        .named("tags-input")
        .transition(Properties::COLOR | Properties::SHADOW)
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(8.0)
        .align_items(Align::Center)
        .radius(8.0)
        .border(1.0)
        .border_color(move || t.colors().input)
        .background(move || t.colors().background)
        .padding_x(8.0)
        .padding_y(4.0)
        .text_size(14.0)
        .line_height(20.0)
        .shadow(
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.05)),
        )
        .cursor(Cursor::Text);

    TagsInputRoot {
        root,
        field,
        tags: Bind::default(),
        text: Bind::default(),
        suffix: None,
        item: Rc::new(|part| {
            gui::row(|lay| {
                lay.hug(part.text());
                lay.hug(part.delete());
            })
        }),
        invalid: Prop::fixed(false),
        disabled: Prop::fixed(false),
        delimiter: Prop::fixed(Delimiter::Char(',')),
        max: Prop::fixed(0),
        add_on_enter: Prop::fixed(true),
        add_on_tab: Prop::fixed(false),
        add_on_paste: Prop::fixed(false),
        add_on_blur: Prop::fixed(false),
        duplicate: Prop::fixed(false),
    }
}

impl Fluent for TagsInputRoot {}
impl Styled for TagsInputRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}
impl TagsInputRoot {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.tags = self.tags.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value<S: Into<String>>(mut self, values: impl IntoIterator<Item = S>) -> Self {
        self.tags = self.tags.with_default(values.into_iter().map(Into::into).collect());
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, callback: impl Into<gui::Callback<Vec<String>>>) -> Self {
        self.tags = self.tags.on_change(callback);
        self
    }
    /// Binds the unfinished text separately from the committed tag list.
    pub fn text(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = self.text.with_model(text);
        self
    }
    /// Places the supplied element after the tag entry.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_element());
        self
    }
    /// Supplies the view used to render each tag.
    pub fn items(mut self, view: impl Fn(TagParts) -> Div + 'static) -> Self {
        self.item = Rc::new(view);
        self
    }
    /// Marks the input as invalid when the supplied value is true.
    pub fn invalid<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.invalid = Prop(value.into_value());
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }
    /// Selects the separator used to split entered text into tags.
    pub fn delimiter<M>(mut self, value: impl IntoValue<Delimiter, M>) -> Self {
        self.delimiter = Prop(value.into_value());
        self
    }
    /// Limits the number of accepted tags.
    pub fn max<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.max = Prop(value.into_value());
        self
    }
    /// Controls whether pressing Enter commits the current text as a tag.
    pub fn add_on_enter<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.add_on_enter = Prop(value.into_value());
        self
    }
    /// Controls whether pressing Tab commits the current text as a tag.
    pub fn add_on_tab<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.add_on_tab = Prop(value.into_value());
        self
    }
    /// Controls whether pasted text is committed as tags.
    pub fn add_on_paste<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.add_on_paste = Prop(value.into_value());
        self
    }
    /// Controls whether leaving the input commits its text as a tag.
    pub fn add_on_blur<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.add_on_blur = Prop(value.into_value());
        self
    }
    /// Controls whether an existing tag value can be added again.
    pub fn duplicate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.duplicate = Prop(value.into_value());
        self
    }
}

impl IntoElement for TagsInputRoot {
    fn into_element(self) -> Element {
        once::component(move || {
            let text = once::use_model(self.text);
            let field = TextField::new(text.get_untracked().unwrap_or_default());
            crate::form::bind_field(field, text);
            let config = move || {
                TagsConfig::default()
                    .delimiter(self.delimiter.get())
                    .max(self.max.get())
                    .add_on_enter(self.add_on_enter.get())
                    .add_on_tab(self.add_on_tab.get())
                    .add_on_paste(self.add_on_paste.get())
                    .add_on_blur(self.add_on_blur.get())
                    .duplicates(self.duplicate.get())
            };
            let tags = TagsInput::strings(
                Bound::new(once::use_model(self.tags)),
                field,
                gui::untracked(&config),
                primitives::use_direction(None),
            );
            gui::watch(config, move |v, _| tags.set_config(v.clone()));
            let availability = move || Availability::from_disabled(self.disabled.get());
            tags.set_availability(gui::untracked(&availability));
            gui::watch(availability, move |v, _| tags.set_availability(*v));
            let t = crate::use_theme();
            let invalid = gui::Computed::new(move || self.invalid.get());
            let rows = gui::component::each(
                move || {
                    let mut occurrences = gui::hash::Map::<String, usize>::default();
                    tags.tags()
                        .into_iter()
                        .map(|tag| {
                            let index = occurrences.entry(tag.clone()).or_default();
                            let key = (tag, *index);
                            *index = index.saturating_add(1);
                            key
                        })
                        .collect()
                },
                Clone::clone,
                move |row| {
                    let item = (self.item)(TagParts { tags, row })
                        .named("tags-input-item")
                        .height(20.0)
                        .align_items(Align::Center)
                        .radius(8.0)
                        .background(move || t.colors().secondary)
                        .text_color(move || t.colors().secondary_foreground)
                        .ring(move || {
                            (tags.selected() == Some(row.index())).then(|| Ring::new(2.0, t.colors().ring).offset(2.0))
                        });
                    tags.item_at(item, move || row.index())
                },
            );
            tags.root(self.root)
                .aria_invalid(move || invalid.get())
                .with_interaction(move |d, i| {
                    d.border_color(move || {
                        let t = t.colors();
                        if invalid.get() {
                            t.destructive
                        } else if i.focus_within() {
                            t.ring
                        } else {
                            t.input
                        }
                    })
                    .ring(move || {
                        i.focus_within().then(|| {
                            let t = t.colors();
                            Ring::new(
                                3.0,
                                if invalid.get() {
                                    t.destructive.opacity(if t.dark { 0.4 } else { 0.2 })
                                } else {
                                    t.ring.opacity(0.5)
                                },
                            )
                        })
                    })
                })
                .child(rows)
                .child(self.field.mount(tags))
                .child(self.suffix)
        })
        .into_element()
    }
}

/// Provides the label and removal control for one tag.
#[derive(Clone, Copy)]
pub struct TagParts {
    tags: TagsInput<String>,
    row: Row<(String, usize), (String, usize)>,
}

impl TagParts {
    /// Displays the value of this tag in its label.
    pub fn text(self) -> Div {
        div()
            .named("tags-input-item-text")
            .padding_y(2.0)
            .padding_x(8.0)
            .text_size(14.0)
            .line_height(20.0)
            .radius(6.0)
            .child(self.row.key().0)
    }
    /// Builds a control that removes this tag.
    pub fn delete(self) -> Div {
        let root = div()
            .named("tags-input-item-delete")
            .display(Display::Flex)
            .radius(6.0)
            .background(Color::TRANSPARENT)
            .margin_right(4.0)
            .cursor(Cursor::Pointer)
            .focusable()
            .with_interaction(|d, i| d.dim_touched(i, 1.0))
            .child(icon(Icon::X));
        self.tags
            .delete_at(root, move || self.row.index(), move || self.row.key().0)
    }
}

type KeyHandler = gui::Callback<KeyEvent, bool>;

/// Configures text entry and key handling for the unfinished tag.
#[derive(Clone)]
pub struct TagsInputInput {
    placeholder: Prop<String>,
    keys: Option<Prop<KeyHandler>>,
}

/// Creates the text entry used to compose new tags.
pub fn tags_input_input() -> TagsInputInput {
    TagsInputInput {
        placeholder: Prop::fixed(String::new()),
        keys: None,
    }
}
impl TagsInputInput {
    /// Sets the hint displayed while the input is empty.
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = Prop(value.into_value());
        self
    }
    /// Installs a handler for key-down events on the text entry.
    pub fn on_key_down(mut self, f: impl Into<KeyHandler>) -> Self {
        self.keys = Some(Prop::fixed(f.into()));
        self
    }
    /// Binds the key-down handler used by the text entry.
    pub fn key_handler<M>(mut self, handler: impl IntoValue<KeyHandler, M>) -> Self {
        self.keys = Some(Prop(handler.into_value()));
        self
    }
    fn mount(self, tags: TagsInput<String>) -> gui::TextInput {
        let t = crate::use_theme();
        text_input(&tags.field())
            .named("tags-input-input")
            .placeholder(self.placeholder)
            .placeholder_color(move || t.colors().muted_foreground)
            .text_color(move || t.colors().foreground)
            .text_size(14.0)
            .line_height(20.0)
            .min_height(20.0)
            .flex(Flex::grow(1.0))
            .background(Color::TRANSPARENT)
            .padding_x(4.0)
            .on_key_down(move |ev| {
                self.keys
                    .as_ref()
                    .is_some_and(|f| f.get().call(ev.clone()) == Some(true))
                    || tags.key(ev)
            })
    }
}
