//! Select (`ui/select`): a trigger showing the chosen value, opening a list
//! of items below it (`position="popper"`, shadcn's default) or over it with
//! the chosen item on the value (`item-aligned`). The list is as tall as the
//! window lets it be; past that it scrolls, with a chevron at each end that
//! scrolls it while the pointer rests on it. It behaves as a menu: the
//! pointer and the arrow keys highlight, Enter picks, typing jumps, Escape
//! and a click outside close, and closing gives focus back to the trigger.
//!
//! [`select`](fn@crate::select) is reka's `SelectRoot` and its `SelectTrigger` in one box,
//! since the list floats against the trigger. It keeps what is chosen (its
//! [`Bind`](gui::Bind): a model, a value the caller keeps, or a default; one value
//! with `Option<String>`, several with `Vec<String>`), and its body makes
//! the trigger's value and the list, once (ADR-0026, the slice's select):
//! the list is one held layer that sleeps while closed (ADR-0037, A1), so
//! opening and closing it mounts nothing.
//!
//! ```ignore
//! select(fruit, |cx| {
//!     vec![
//!         cx.value("Select a fruit"),
//!         cx.content(|c| vec![c.item("apple", "Apple").finish()]).finish(),
//!     ]
//! })
//! .width(180.0)
//! ```

use std::rc::Rc;

use gui::Color;
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Div, Element, FocusHandle, Icon, Style, div, icon, text_bound};

use crate::checkbox::Class;
use primitives::Availability;
use primitives::listbox::{Bound, Choice};
use primitives::select::Select;

use crate::design::use_design;
use crate::dropdown_menu::{MenuItem, menu_row};

use crate::focus::StateLook;
use crate::part::{Brand, PartContent, ScopedPart};
use gui::layout::lay::{Lay, column, kind::Column};

/// The placement scope of the trigger display and popup.
pub enum SelectParent {}
/// The placement scope for option rows in a viewport or group.
pub enum OptionsParent {}
/// A child accepted only by the matching select scope.
pub type SelectPart<'s> = ScopedPart<'s, SelectParent>;
/// A child accepted only by the matching options scope.
pub type OptionPart<'s> = ScopedPart<'s, OptionsParent>;
use crate::theme::{ColorRole, Tone, use_theme};

/// What a select or a combobox holds: one value (`Option<String>`), or
/// several (`Vec<String>`, reka's `multiple`); the default is none. The
/// devtools show it as `{:?}` prints it.
pub trait SelectModel: Choice<String> + std::fmt::Debug {}

impl<M: Choice<String> + std::fmt::Debug> SelectModel for M {}

type SelectHandle<M> = Select<String, M>;

/// Where the list opens (`<SelectContent position>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SelectPosition {
    /// Below the trigger, at least as wide, on the side with room.
    #[default]
    Popper,
    /// Over the trigger, the chosen item (else the first) on the value.
    ItemAligned,
}

/// Selects the dimensions used to lay out the select.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SelectSize {
    /// Makes the select trigger 36 px tall.
    #[default]
    Default,
    /// Makes the select trigger 32 px tall.
    Sm,
}

/// The select as [`select`] returns it: style the trigger, set what it is
/// given, and place it.
#[must_use]
pub struct SelectRoot<M: SelectModel> {
    trigger: Div,
    value: Bind<M>,
    open: Bind<bool>,
    disabled: Value<bool>,
    required: Value<bool>,
    body: Rc<dyn Fn(SelectHandle<M>) -> Vec<Element>>,
}

fn flag(value: &Value<bool>) -> bool {
    match value {
        Value::Fixed(v) => *v,
        Value::Bound(read) => read(),
    }
}

fn bind_flag(value: Value<bool>, apply: impl Fn(bool) + 'static) {
    match value {
        Value::Fixed(v) => apply(v),
        Value::Bound(read) => {
            gui::Effect::new(move || apply(read()));
        }
    }
}

/// What the body of [`select`] is given: the parts of this select. `Copy`.
pub struct SelectCx<'s, M: SelectModel> {
    brand: Brand<'s>,
    select: Select<String, M>,
}

impl<'s, M: SelectModel> Clone for SelectCx<'s, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'s, M: SelectModel> Copy for SelectCx<'s, M> {}

/// The select choosing by `value` (its form fixed here), its trigger's
/// value and its list made by `body`, once, in the select's own scope: a
/// box showing what `body` gives ([`SelectCx::value`], usually) and a
/// chevron, muted while nothing is chosen. A press, Enter, Space or an
/// arrow key opens its [`SelectCx::content`]; typing a letter while closed
/// chooses the item it reaches. Style it as the trigger.
pub fn select<M: SelectModel>(
    value: impl Into<Bind<M>>,
    body: impl for<'s> Fn(SelectCx<'s, M>) -> Vec<SelectPart<'s>> + 'static,
) -> SelectRoot<M> {
    SelectRoot {
        trigger: trigger_box(),
        value: value.into(),
        open: Bind::default(),
        disabled: Value::Fixed(false),
        required: Value::Fixed(false),
        body: Rc::new(move |select| {
            body(SelectCx {
                select,
                brand: Default::default(),
            })
            .into_iter()
            .map(ScopedPart::take)
            .collect()
        }),
    }
}

fn trigger_box() -> Div {
    let design = use_design();
    let theme = use_theme();
    let i = Interaction::new();
    let look = crate::input::FieldLook::new();
    look.state(look.surface(div()), move || i.focus_visible(), || false)
        .named("select-trigger")
        .interaction(i)
        .background(move || look.fill(false, i.hovered()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(6.0)
        .padding(move || {
            let select = design.select();
            gui::style::Edges {
                left: select.trigger_start(design.field().padding[0]),
                right: select.trigger_end,
                top: 8.0,
                bottom: 8.0,
            }
        })
        .text_size(move || theme.text(design.text().field).size)
        .line_height(move || theme.text(design.text().field).line_height)
        .nowrap(true)
        .cursor_disabled(i)
        .dim_disabled(i, 0.5)
        .height(move || design.size().default_size)
}

impl<M: SelectModel> SelectRoot<M> {
    /// Whether the list is open, kept by the caller (`v-model:open`), told
    /// (`@update:open`) or opening from the start (`default-open`).
    pub fn open(mut self, open: impl Into<Bind<bool>>) -> Self {
        self.open = open.into();
        self
    }

    /// Open from the start, when no open model is given (`default-open`).
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Call `f` each time the list opens or closes (`@update:open`).
    pub fn on_open_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// The trigger's height (`size="sm"`: 32px; 36px by default).
    pub fn size(self, size: SelectSize) -> Self {
        let design = use_design();
        let theme = use_theme();
        match size {
            SelectSize::Default => self
                .height(move || design.size().default_size)
                .radius(move || theme.corner(design.corners().field)),
            SelectSize::Sm => self
                .height(move || design.size().sm)
                .radius(move || theme.corner(design.select().small_corner)),
        }
    }

    /// Not usable: it does not open, focus or choose, and its items are
    /// disabled with it.
    pub fn disabled<K>(mut self, disabled: impl IntoValue<bool, K>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// A form needs something chosen (`required`): the trigger is told to
    /// assistive technology as a required combobox. No look of its own.
    pub fn required<K>(mut self, required: impl IntoValue<bool, K>) -> Self {
        self.required = required.into_value();
        self
    }
}

impl<M: SelectModel> Fluent for SelectRoot<M> {}

impl<M: SelectModel> Styled for SelectRoot<M> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.trigger.style_and_bindings()
    }

    fn node_interaction(&self) -> Option<gui::Interaction> {
        self.trigger.node_interaction()
    }
}

impl<M: SelectModel> crate::form::FormControl for SelectRoot<M> {
    fn invalid<K>(self, invalid: impl gui::value::IntoValue<bool, K>) -> Self {
        self.invalid(invalid)
    }
}

impl<M: SelectModel> SelectRoot<M> {
    /// Marks the input as invalid when the supplied value is true.
    pub fn invalid<K>(mut self, invalid: impl IntoValue<bool, K>) -> Self {
        let invalid = invalid.into_value();
        let look = crate::input::FieldLook::new();
        self.trigger = self.trigger.with_interaction(move |d, i| {
            let aria = invalid.clone();
            look.state(
                d.aria_invalid(move || flag(&aria)),
                move || i.focus_visible(),
                move || flag(&invalid),
            )
        });
        self
    }
}

impl<M: SelectModel> IntoElement for SelectRoot<M> {
    fn into_element(self) -> Element {
        let Self {
            trigger,
            value,
            open,
            disabled,
            required,
            body,
        } = self;
        once::component(move || {
            let value = once::use_model(value);
            let open = once::use_model(open);
            let select: Select<String, M> =
                Select::new(Bound::new(value), Bound::new(open), primitives::use_direction(None));
            bind_flag(disabled, move |v| {
                select.set_availability(Availability::from_disabled(v))
            });
            bind_flag(required, move |v| select.set_required(v));
            select.keep_known();
            let th = use_theme();
            let mut root = trigger;
            let base = root.style_mut().content.color;
            let root = root
                .text_color(move || {
                    if select.is_empty() {
                        Some(th.color(ColorRole::MutedForeground))
                    } else {
                        base
                    }
                })
                .children(body(select))
                .child(
                    // vega `cn-select-trigger-icon`: `text-muted-foreground size-4`, no opacity (style-vega.css:963).
                    icon(Icon::ChevronDown).text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground))),
                );
            select.trigger_bound(root)
        })
        .named("select")
        .into_element()
    }
}

impl<'s, M: SelectModel> SelectCx<'s, M> {
    /// The select's primitive, for a look of its own.
    #[must_use]
    pub fn primitive(self) -> Select<String, M> {
        self.select
    }

    /// `<SelectValue placeholder>`: the chosen items' labels, joined by
    /// `, `, or `placeholder`.
    pub fn value(self, placeholder: impl Into<String>) -> SelectPart<'s> {
        let placeholder = placeholder.into();
        let s = self.select;
        ScopedPart::new(
            text_bound(move || s.shown().unwrap_or_else(|| placeholder.clone()))
                .named("select-value")
                .node_ref(self.select.value_part())
                .truncate(true)
                .nowrap(true)
                .overflow_x(Overflow::Hidden)
                .min_width(0.0),
        )
    }

    /// Custom trigger contents, e.g. a currency symbol.
    pub fn display(self, child: impl PartContent) -> SelectPart<'s> {
        ScopedPart::new(child)
    }

    /// The floating list (`<SelectContent>`): `bg-popover
    /// text-popover-foreground relative
    /// max-h-(--reka-select-content-available-height) min-w-[8rem]
    /// overflow-x-hidden overflow-y-auto rounded-md border shadow-md`,
    /// holding the scroll-up chevron, the viewport (`p-1`) with what
    /// `items` makes, and the scroll-down chevron. Styles go on the list.
    /// Closed, its items stay laid out out of sight, as reka keeps them, so
    /// the trigger knows their labels; they are the same instances open
    /// and closed.
    pub fn content(
        self,
        items: impl for<'c> FnOnce(ContentCx<'c, M>) -> Vec<OptionPart<'c>> + 'static,
    ) -> SelectContent<'s, M> {
        self.content_layout(move |cx, slots| {
            for item in items(cx) {
                slots.push(item);
            }
        })
    }

    /// Build the popup with typed column slots, including keyed or conditional rows.
    pub fn content_layout(
        self,
        items: impl for<'c> FnOnce(ContentCx<'c, M>, &mut SelectSlots<'_, 'c, M>) + 'static,
    ) -> SelectContent<'s, M> {
        SelectContent {
            select: self.select,
            brand: Default::default(),
            root: content_box(),
            position: SelectPosition::default(),
            items: Box::new(move |select, position| {
                let design = use_design();
                let theme = use_theme();
                let row_style = gui::Preset::new(|style| {
                    style
                        .padding(move || {
                            let [left, y] = design.menu_row_padding();
                            gui::style::Edges {
                                left,
                                right: 32.0,
                                top: y,
                                bottom: y,
                            }
                        })
                        .gap(move || design.select().item_gap)
                        .radius(move || theme.corner(design.menu_row_corner()))
                });
                let cx = ContentCx {
                    select,
                    position,
                    row_style: &row_style,
                    brand: Default::default(),
                };
                column(|lay| items(cx, &mut SelectSlots { cx, lay }))
                    .provide_content(theme.bind_text(move || design.text().item))
            }),
        }
    }
}

fn content_box() -> Div {
    let th = use_theme();
    let design = use_design();
    crate::dropdown_menu::menu_surface(th)
        .named("select-content")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(move || design.select().min_width)
        .overflow(Overflow::Hidden)
        .shadow([
            Shadow::default()
                .x(0.0)
                .y(4.0)
                .blur(6.0)
                .spread(-1.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(2.0)
                .blur(4.0)
                .spread(-2.0)
                .color(Color::BLACK.opacity(0.1)),
        ])
}

/// A popup description. Call [`Self::finish`] to place it in its select.
#[must_use]
pub struct SelectContent<'s, M: SelectModel> {
    brand: Brand<'s>,
    select: Select<String, M>,
    root: Div,
    position: SelectPosition,
    items: Box<dyn FnOnce(SelectHandle<M>, SelectPosition) -> Div>,
}

impl<'s, M: SelectModel> SelectContent<'s, M> {
    /// Where the list opens (`position="…"`; below the trigger by default).
    pub fn position(mut self, position: SelectPosition) -> Self {
        self.position = position;
        self
    }
}

impl<'s, M: SelectModel> Fluent for SelectContent<'s, M> {}

impl<'s, M: SelectModel> Styled for SelectContent<'s, M> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<'s, M: SelectModel> SelectContent<'s, M> {
    /// Return this popup to its select.
    pub fn finish(self) -> SelectPart<'s> {
        let Self {
            select: s,
            root,
            position,
            items,
            ..
        } = self;
        let items = items(s, position);
        ScopedPart::new(content_tree(&s, root, items, position == SelectPosition::ItemAligned))
    }
}

/// Model-independent construction of the held popup. The primitive supplies behaviour.
trait Parts {
    fn viewport(&self, root: Div, aligned: bool) -> Div;
    fn scroll_control(&self, up: bool) -> Element;
    fn layer(&self, root: Div, aligned: bool) -> Element;
}

fn content_tree(parts: &dyn Parts, root: Div, items: Div, aligned: bool) -> Element {
    // The root's column stretches the viewport across it (`w-full`): a
    // percentage would resolve before the root's min width applies.
    let design = use_design();
    let viewport = parts.viewport(
        items
            .named("select-viewport")
            .min_height(0.0)
            .overflow_y(Overflow::Scroll)
            .overflow_x(Overflow::Hidden)
            .scrollbar_hidden(true)
            .padding(move || design.menu_panel_padding()),
        aligned,
    );
    let root = root
        .child(parts.scroll_control(true))
        .child(viewport)
        .child(parts.scroll_control(false));
    parts.layer(root, aligned)
}

impl<M: SelectModel> Parts for Select<String, M> {
    fn viewport(&self, root: Div, aligned: bool) -> Div {
        Select::viewport(*self, root, aligned)
    }
    fn scroll_control(&self, up: bool) -> Element {
        let s = *self;
        show(
            move || s.is_open() && if up { s.can_scroll().0 } else { s.can_scroll().1 },
            move || scroll_button(s, if up { Icon::ChevronUp } else { Icon::ChevronDown }, up),
        )
        .into_element()
    }
    fn layer(&self, root: Div, aligned: bool) -> Element {
        let s = *self;
        let popper = primitives::select::POPPER.side_offset(4.0).positioning();
        s.content_bound(root, s.positioning(aligned, popper)).into_element()
    }
}

/// `<SelectScrollUpButton>` (or down): `flex cursor-default items-center
/// justify-center py-1` around a `size-4` chevron; while the pointer is on
/// it the list scrolls an item at a time.
fn scroll_button<M: SelectModel>(s: Select<String, M>, chevron: Icon, up: bool) -> Div {
    let d = div()
        .named("select-scroll-button")
        .display(Display::Flex)
        .flex_shrink(0.0)
        .cursor(Cursor::Default)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .padding_y(4.0)
        .child(icon(chevron));
    s.scroll_button(d, up)
}

/// What the closure of [`SelectCx::content`] is given: the list's items,
/// groups, labels and separators. `Copy`, so an item can be made in an
/// `each` row.
pub struct ContentCx<'s, M: SelectModel> {
    brand: Brand<'s>,
    select: Select<String, M>,
    position: SelectPosition,
    row_style: &'s gui::Preset,
}

impl<'s, M: SelectModel> Clone for ContentCx<'s, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'s, M: SelectModel> Copy for ContentCx<'s, M> {}

impl<'s, M: SelectModel> ContentCx<'s, M> {
    /// A group has exactly one label (fixed or bound) and the same slots as the viewport.
    pub fn group<L>(
        self,
        label: impl IntoValue<String, L>,
        items: impl for<'g> FnOnce(ContentCx<'g, M>, &mut SelectSlots<'_, 'g, M>),
    ) -> OptionPart<'s> {
        let target = gui::NodeRef::new();
        let root = column(|r| {
            r.hug(group_label(label.into_value(), target));
            let cx = ContentCx {
                select: self.select,
                position: self.position,
                row_style: self.row_style,
                brand: Default::default(),
            };
            items(cx, &mut SelectSlots { cx, lay: r });
        });
        ScopedPart::new(primitives::select::group(root.named("select-group"), target))
    }

    /// `bg-border pointer-events-none -mx-1 my-1 h-px`.
    pub fn separator(self) -> OptionPart<'s> {
        ScopedPart::new(primitives::select::separator(
            crate::dropdown_menu::menu_separator(use_theme()).named("select-separator"),
        ))
    }

    /// An item choosing `value`, named by its fixed or bound `label` (add content with
    /// `.child`); a chosen one carries a check on the right (`absolute
    /// right-2 size-3.5`, muted as the `[&_svg]` rule makes it).
    pub fn item<L>(self, value: impl Into<String>, label: impl IntoValue<String, L>) -> SelectItem<'s, M> {
        SelectItem {
            cx: self,
            value: value.into(),
            label: label.into_value(),
            disabled: Value::Fixed(false),
            children: Vec::new(),
            class: None,
        }
    }
}

/// The column slots belong to this particular list or group.
pub struct SelectSlots<'lay, 's, M: SelectModel> {
    cx: ContentCx<'s, M>,
    lay: &'lay mut Lay<Column>,
}
impl<'s, M: SelectModel> SelectSlots<'_, 's, M> {
    /// Appends one option part to the column at its intrinsic height.
    pub fn push(&mut self, item: OptionPart<'s>) {
        self.lay.hug(item.take());
    }

    /// A conditional group of rows, mounted together in their column.
    pub fn show(
        &mut self,
        when: impl Fn() -> bool + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>) + 'static,
    ) {
        let (select, position) = (self.cx.select, self.cx.position);
        let row_style = self.cx.row_style.clone();
        self.lay.hug(show(when, move || {
            column(|lay| {
                let cx = ContentCx {
                    select,
                    position,
                    row_style: &row_style,
                    brand: Default::default(),
                };
                view(cx, &mut SelectSlots { cx, lay });
            })
        }));
    }
    /// Emit the slots for each stable key directly into this column.
    pub fn each<V, K>(
        &mut self,
        items: impl Fn() -> Vec<V> + 'static,
        key: impl Fn(&V) -> K + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>, gui::component::Row<V, K>) + 'static,
    ) where
        V: Clone + Eq + 'static,
        K: Clone + Eq + std::hash::Hash + std::fmt::Debug + 'static,
    {
        let (select, position) = (self.cx.select, self.cx.position);
        let row_style = self.cx.row_style.clone();
        self.lay.each(items, key, move |lay, row| {
            let cx = ContentCx {
                select,
                position,
                row_style: &row_style,
                brand: Default::default(),
            };
            view(cx, &mut SelectSlots { cx, lay }, row);
        });
    }
    /// Replace the emitted slots when the chosen key changes.
    pub fn dynamic<K: Clone + Eq + std::fmt::Debug + 'static>(
        &mut self,
        which: impl Fn() -> K + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>, &K) + 'static,
    ) {
        let (select, position) = (self.cx.select, self.cx.position);
        let row_style = self.cx.row_style.clone();
        self.lay.dynamic_view(which, move |lay, k| {
            let cx = ContentCx {
                select,
                position,
                row_style: &row_style,
                brand: Default::default(),
            };
            view(cx, &mut SelectSlots { cx, lay }, k);
        });
    }
}

fn label_text(label: Value<String>) -> gui::Text {
    match label {
        Value::Fixed(text) => gui::text(text),
        Value::Bound(read) => text_bound(move || read()),
    }
}

fn group_label(label: Value<String>, target: gui::NodeRef) -> Div {
    let th = use_theme();
    let design = use_design();
    div()
        .named("select-label")
        .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .padding_x(move || design.menu_row_padding()[0])
        .padding_y(move || design.select().label_y)
        .text_size(12.0)
        .line_height(16.0)
        .child(primitives::select::group_label(label_text(label), target))
}

/// An option description. Call [`Self::finish`] to place it in its viewport or group.
#[must_use]
pub struct SelectItem<'s, M: SelectModel> {
    cx: ContentCx<'s, M>,
    value: String,
    label: Value<String>,
    disabled: Value<bool>,
    children: Vec<Element>,
    class: Option<Class>,
}

impl<'s, M: SelectModel> SelectItem<'s, M> {
    /// Not usable: a value, or a closure read by the item's bindings.
    pub fn disabled<K>(mut self, disabled: impl IntoValue<bool, K>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl PartContent) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Classes after the item's own, its highlight's included.
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(Rc::new(f));
        self
    }
}

impl<'s, M: SelectModel> SelectItem<'s, M> {
    /// Return the option to the group or viewport that created it.
    pub fn finish(self) -> OptionPart<'s> {
        let Self {
            cx,
            value,
            label,
            disabled,
            children,
            class,
            ..
        } = self;
        let th = use_theme();
        let s = cx.select;
        let fixed = match &disabled {
            Value::Fixed(d) => Some(*d),
            Value::Bound(_) => None,
        };
        let menu_item = MenuItem {
            disabled: fixed.unwrap_or(false),
            ..MenuItem::default()
        };
        let lit = {
            let v = value.clone();
            move || s.is_highlighted(&v)
        };
        let color_lit = lit.clone();
        let mut d = menu_row(menu_item)
            .provide_content(gui::style::ContentStyle::default())
            .preset(cx.row_style)
            .background(move || lit().then(|| th.color(ColorRole::Accent)))
            .text_color(move || color_lit().then(|| th.color(ColorRole::AccentForeground)));
        if let Value::Bound(f) = &disabled {
            let f = Rc::clone(f);
            d = d.opacity(move || if f() { 0.5 } else { 1.0 });
        }
        let chosen = value.clone();
        let item_text = label_text(label.clone()).named("select-item-text");
        let item_text = if cx.position == SelectPosition::ItemAligned {
            item_text.node_ref(s.alignment_part(value.clone()))
        } else {
            item_text
        };
        let d = d
            .named("select-item")
            .width(pct(100.0))
            .child(
                div()
                    .position(Position::Absolute)
                    .right(8.0)
                    .display(Display::Flex)
                    .size(14.0)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .child(show(
                        move || s.holds(&chosen),
                        move || {
                            icon(Icon::Check)
                                .named("select-check")
                                .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
                        },
                    )),
            )
            .child(item_text)
            .children(children);
        let d = match &class {
            Some(f) => f(d),
            None => d,
        };
        let availability = move || {
            Availability::from_disabled(match &disabled {
                Value::Fixed(d) => *d,
                Value::Bound(f) => f(),
            })
        };
        let focus = FocusHandle::new();
        ScopedPart::new(match label {
            Value::Fixed(label) => {
                let known = Rc::<str>::from(label.as_str());
                s.item_bound(d.aria_label(label), value, known, focus, availability)
            }
            Value::Bound(read) => {
                let name = Rc::clone(&read);
                s.item_bound(
                    d.aria_label(move || name()),
                    value,
                    move || Rc::<str>::from(read()),
                    focus,
                    availability,
                )
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use gui::{Scenario, Signal, on_unmounted, text};

    gui::engine_local! {
        /// The probes set up and unmounted so far.
        [Fork] static PROBES: Cell<(u32, u32)> = Cell::new((0, 0));
    }

    /// A component counting its setups and unmounts.
    fn probe() -> Element {
        once::component(|| {
            PROBES.set((PROBES.get().0.saturating_add(1), PROBES.get().1));
            on_unmounted(|| PROBES.set((PROBES.get().0, PROBES.get().1.saturating_add(1))));
            text("probe")
        })
        .into_element()
    }

    #[test]
    fn narrow_trigger_keeps_the_design_minimum_after_a_switch() {
        let mut scene = Scenario::measuring(
            || {
                div()
                    .child(
                        select(Bind::default_value(None::<String>), |cx| {
                            vec![cx.value("A"), cx.content(|c| vec![c.item("a", "A").finish()]).finish()]
                        })
                        .width(80.0)
                        .default_open(true),
                    )
                    .into_element()
            },
            320,
            200,
            1.0,
        )
        .expect("mount select");
        let design = use_design();
        let mut narrow = crate::design::NOVA;
        narrow.parts.select.min_width = 128.0;
        let mut node = None;
        let mut counts = None;
        for (style, expected) in [
            (crate::design::VEGA, 144.0),
            (narrow, 128.0),
            (crate::design::NOVA, 144.0),
        ] {
            scene.act("set style", || design.set(style));
            scene.settle().expect("open popup");
            let content = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("select-content"))
                .expect("popup");
            assert_eq!(content.id, *node.get_or_insert(content.id));
            assert_eq!(content.bounds(gui::inspect::OUTSIDE).width, expected);
            let stats = gui::component::stats();
            let current = (stats.setups, stats.unmounts);
            assert_eq!(current, *counts.get_or_insert(current));
        }
    }

    /// Issue 271 (ENGINE-COST, D226): opening and closing a select re-runs
    /// the bindings of the options whose highlight flips, not of every
    /// option, so the count is the same at 10 and at 200 options. Before,
    /// every option's background and text colour read the one highlight
    /// signal: 2 per option.
    #[test]
    fn opening_and_closing_reruns_the_same_bindings_at_any_option_count() {
        let counts = |n: usize| {
            let open = Signal::new(false);
            let mut scene = Scenario::measuring(
                move || {
                    select(Bind::default_value(None::<String>), move |cx| {
                        vec![
                            cx.value("Pick"),
                            cx.content(move |c| {
                                (0..n)
                                    .map(|i| c.item(format!("o{i}"), format!("Option {i}")).finish())
                                    .collect()
                            })
                            .finish(),
                        ]
                    })
                    .open(open)
                    .width(180.0)
                    .into_element()
                },
                400,
                300,
                1.0,
            )
            .expect("mount select");
            scene.settle().expect("settled");
            let mut out = Vec::new();
            for up in [true, false, true, false] {
                scene.act("toggle", || open.set(up));
                out.push(scene.frame("toggled").expect("frame").bindings);
                scene.settle().expect("settled");
            }
            out
        };
        let (few, many) = (counts(10), counts(200));
        assert_eq!(
            few, many,
            "open/close bindings grew with the options: {few:?} vs {many:?}"
        );
    }

    #[test]
    fn frame_review_open_select_switches_to_square_ring() {
        let mut scene = Scenario::measuring(
            || {
                select(Bind::default_value(None::<String>), |cx| {
                    vec![
                        cx.value("Pick"),
                        cx.content(|c| vec![c.item("a", "A").finish()]).finish(),
                    ]
                })
                .default_open(true)
                .into_element()
            },
            320,
            200,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        let part = |scene: &Scenario, name| {
            scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .unwrap()
                .clone()
        };
        let before = part(&scene, "select-content");
        let row = part(&scene, "select-item");
        scene.act("flush", || {
            use_design().update(|d| {
                d.parts.menu.frame = crate::design::MenuFrame::Flush;
                d.corners.popup = crate::design::Corner::None;
                d.density.menu.item[1] += 4.0;
            })
        });
        scene.settle().unwrap();
        let after = part(&scene, "select-content");
        let padded = part(&scene, "select-item");
        assert_eq!(padded.id, row.id);
        assert_eq!(
            padded.bounds(gui::inspect::OUTSIDE).height,
            row.bounds(gui::inspect::OUTSIDE).height + 8.0
        );
        assert_eq!(after.id, before.id);
        assert_eq!(after.look.shape.radii(), gui::style::Corners::all(0.0));
        assert_eq!(after.look.border, gui::style::Edges::all(0.0));
        assert_eq!(
            after.look.ring,
            Some(Ring::new(1.0, use_theme().color(ColorRole::Foreground).opacity(0.1)))
        );
    }

    #[test]
    fn item_aligned_select_follows_the_mounted_option_text() {
        let selected = Signal::new(Some(String::from("b")));
        let mut s = Scenario::measuring(
            move || {
                div()
                    .padding_top(120.0)
                    .padding_left(60.0)
                    .child(
                        select(selected, |cx| {
                            vec![
                                cx.value("Pick"),
                                cx.content(|c| {
                                    ["a", "b"]
                                        .map(|v| c.item(v, v.to_owned()).finish())
                                        .into_iter()
                                        .collect()
                                })
                                .position(SelectPosition::ItemAligned)
                                .finish(),
                            ]
                        })
                        .default_open(true)
                        .width(180.0),
                    )
                    .into_element()
            },
            480,
            360,
            1.0,
        )
        .expect("scenario");
        for (v, ordinal) in [("b", 1), ("a", 0)] {
            s.act("select", || selected.set(Some(v.to_owned())));
            s.settle().expect("placed");
            let bounds = |name, at| {
                s.last()
                    .nodes
                    .iter()
                    .filter(|n| n.name == Some(name) && !n.look.invisible)
                    .nth(at)
                    .expect("shown part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let item = bounds("select-item-text", ordinal);
            let trigger = bounds("select-trigger", 0);
            assert!((item.x - bounds("select-value", 0).x).abs() < 0.5, "{v} left edge");
            assert!(
                (item.y + item.height / 2.0 - trigger.y - trigger.height / 2.0).abs() < 0.5,
                "{v} vertical centre"
            );
        }
    }

    #[test]
    fn opening_and_closing_keeps_the_items_instances() {
        PROBES.set((0, 0));
        let open = Signal::new(false);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        select(Bind::<Option<String>>::default(), |cx| {
                            vec![
                                cx.value("Pick"),
                                cx.content(|c| {
                                    ["a", "b", "c"]
                                        .map(|v| c.item(v, v.to_uppercase()).child(probe()).finish())
                                        .into_iter()
                                        .collect()
                                })
                                .finish(),
                            ]
                        })
                        .open(open)
                        .width(180.0),
                    )
                    .into_element()
            },
            400,
            400,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        assert_eq!(PROBES.get(), (3, 0), "closed, the items are laid out out of sight");
        let setups = gui::component::stats().setups;
        for up in [true, false, true, false, true] {
            s.act("toggle", || open.set(up));
            s.settle().expect("settled");
            let shown = s
                .last()
                .nodes
                .iter()
                .any(|n| n.name == Some("select-item") && !n.look.invisible && !n.look.dormant);
            assert_eq!(shown, up, "the list shows while open");
        }
        assert_eq!(PROBES.get(), (3, 0), "no item mounted again or unmounted");
        assert_eq!(gui::component::stats().setups, setups, "nothing set up again");
    }

    /// A group is named by its label, and a separator is not read
    /// (`SelectGroup.vue:24-31`, `SelectLabel.vue:20-26`,
    /// `SelectSeparator.vue:14-19`).
    #[test]
    fn a_group_is_named_by_its_label_and_a_separator_is_not_read() {
        let open = Signal::new(true);
        let fruit = Signal::new(vec!["Apple"]);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        select(Bind::<Option<String>>::default(), move |cx| {
                            vec![
                                cx.value("Pick"),
                                cx.content(move |c| {
                                    vec![
                                        c.group("Fruits", |_, r| {
                                            r.each(
                                                move || fruit.get(),
                                                |v| *v,
                                                |g, r, row| {
                                                    r.push(g.item(row.key(), row.key()).finish());
                                                    r.push(g.separator());
                                                },
                                            );
                                        }),
                                        c.separator(),
                                        c.group("Vegetables", |g, r| r.push(g.item("leek", "Leek").finish())),
                                    ]
                                })
                                .finish(),
                            ]
                        })
                        .open(open)
                        .width(180.0),
                    )
                    .into_element()
            },
            400,
            400,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        s.act("insert into the mounted group", || fruit.set(vec!["Pear", "Apple"]));
        s.settle().expect("settled");
        assert!(gui::inspect::find_text(&s.last().nodes, "Pear").is_some());
        assert_eq!(
            s.last()
                .nodes
                .iter()
                .filter(|node| node.name == Some("select-separator"))
                .count(),
            3,
            "one separator for each keyed fruit and one between the groups"
        );
        let mut ts = gui::text::TextSystem::new();
        let tree = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "w", &mut ts);
        let nodes: std::collections::HashMap<_, _> = tree.nodes.iter().cloned().collect();
        let groups: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == gui::Role::Group)
            .collect();
        assert_eq!(groups.len(), 2, "both groups are told");
        let text_of = |id: &accesskit::NodeId| nodes.get(id).and_then(|n| n.value()).map(str::to_owned);
        let names: Vec<Vec<Option<String>>> = groups
            .iter()
            .map(|(_, g)| g.labelled_by().iter().map(text_of).collect())
            .collect();
        assert_eq!(
            names,
            [vec![Some("Fruits".to_owned())], vec![Some("Vegetables".to_owned())]],
            "the labelled group is named by its label; each group owns one label"
        );
        assert!(
            !tree.nodes.iter().any(|(_, n)| n.role() == gui::Role::Splitter),
            "the separator is hidden from assistive technology"
        );
    }
}
