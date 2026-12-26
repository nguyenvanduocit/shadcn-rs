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

use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use gui::Color;
use gui::component::{once, show};
use gui::layout::engine::typed::{Anchor, Edge, Offset};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Div, Element, Icon, Style, div, icon, text_bound};

use crate::checkbox::Class;
use primitives::Availability;
use primitives::collection::Items;
use primitives::listbox::{Bound, Choice, Options, Source};
use primitives::select::Select;

use crate::design::use_design;
use crate::dropdown_menu::{MenuItem, menu_row};

use crate::focus::StateLook;
use crate::part::{Brand, PartContent, ScopedPart};
use gui::list::{ListRow, ListState, virtual_each_in};

/// The placement scope of the trigger display and popup.
pub enum SelectParent {}
/// The placement scope for option rows in a viewport or group.
pub enum OptionsParent {}
/// A child accepted only by the matching select scope.
pub type SelectPart<'s> = ScopedPart<'s, SelectParent>;
/// A child accepted only by the matching options scope.
pub struct OptionPart<'s> {
    brand: Brand<'s>,
    entry: Entry,
}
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
    indicator: Value<bool>,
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
        indicator: Value::Fixed(true),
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
        .dim_touched(i, 0.5)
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

    /// Whether the trigger ends with its chevron; on by default. Off for a
    /// trigger squeezed to its icon, where the chevron would be most of it.
    pub fn indicator<K>(mut self, indicator: impl IntoValue<bool, K>) -> Self {
        self.indicator = indicator.into_value();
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
            indicator,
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
                .child(show(
                    move || flag(&indicator),
                    move || {
                        // vega `cn-select-trigger-icon`: `text-muted-foreground size-4`, no opacity (style-vega.css:963).
                        icon(Icon::ChevronDown).text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
                    },
                ));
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
                let cx = ContentCx::new();
                let mut entries = Vec::new();
                let mut slots = SelectSlots::new(&mut entries);
                items(cx, &mut slots);
                let data = gui::Computed::new(move || Snapshot(Rc::new(Flat::new(&entries))));
                let source: Source<String> = Rc::new(move || data.get().0);
                popup_window(
                    select,
                    position,
                    source,
                    move |index| data.with(|d| d.0.key(index)),
                    move |row| {
                        let flat = data.get_untracked();
                        match flat.0.row(row) {
                            Some(Row::Label { .. }) => {
                                let label = move || {
                                    data.with(|flat| flat.0.heading(usize::try_from(row.index()).ok()?))
                                        .map_or_else(String::new, read_label)
                                };
                                div()
                                    .named("select-group")
                                    .role(gui::Role::GenericContainer)
                                    .child(group_label(label))
                            }
                            Some(Row::Separator { .. }) => primitives::select::separator(
                                crate::dropdown_menu::menu_separator(use_theme())
                                    .named("select-separator")
                                    .role(gui::Role::Splitter),
                            ),
                            Some(Row::Item { index: i, .. }) => {
                                let Some(item) = flat.0.items.get(*i) else { return div() };
                                item_row(
                                    select,
                                    position,
                                    row,
                                    item.value.clone(),
                                    item.body.as_ref().map_or_else(Vec::new, |body| body()),
                                    |d| match &item.class {
                                        Some(class) => class(d),
                                        None => d,
                                    },
                                )
                            }
                            None => div(),
                        }
                    },
                )
            }),
        }
    }

    /// Build the popup from indexed option data. The source returns its
    /// current snapshot and the body builder runs only for mounted items.
    pub fn content_indexed(
        self,
        source: impl Fn() -> Rc<dyn Options<String>> + 'static,
        body: impl Fn(String) -> Vec<Element> + 'static,
    ) -> SelectContent<'s, M> {
        SelectContent {
            select: self.select,
            brand: Default::default(),
            root: content_box(),
            position: SelectPosition::default(),
            items: Box::new(move |select, position| {
                popup_window(
                    select,
                    position,
                    Rc::new(source),
                    move |row| {
                        select
                            .options()
                            .and_then(|o| o.value(usize::try_from(row).ok()?))
                            .map_or(row, |value| gui::key_of(&value))
                    },
                    move |row| {
                        let Some(value) = gui::untracked(|| row_item(select, row).and_then(|(o, i)| o.value(i))) else {
                            return div();
                        };
                        let children = body(value.clone());
                        item_row(select, position, row, value, children, |d| d)
                    },
                )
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

fn popup_window<M: SelectModel>(
    select: SelectHandle<M>,
    position: SelectPosition,
    source: Source<String>,
    key: impl Fn(u64) -> gui::ElementKey + 'static,
    view: impl Fn(ListRow) -> Div + 'static,
) -> Div {
    let design = use_design();
    let theme = use_theme();
    let estimate = gui::untracked(|| theme.text(design.text().item).line_height + 2.0 * design.menu_row_padding()[1]);
    let state = ListState::new(estimate);
    state.fit_rows(Some(f32::MAX));
    state.hide_scrollbar(true);
    select.set_options(state, source, position == SelectPosition::ItemAligned, estimate);
    let list = virtual_each_in(&state, select, key, view, move |viewport| {
        select.viewport(viewport.named("select-viewport"))
    })
    .min_height(0.0)
    .flex_shrink(1.0)
    .role(gui::Role::GenericContainer);
    let viewport = if position == SelectPosition::ItemAligned {
        let (top, bottom) = (gui::NodeRef::new(), gui::NodeRef::new());
        state.set_alignment_overlays(Some(top), Some(bottom));
        gui::column(|lay| {
            lay.fit(1.0, list);
            for up in [true, false] {
                let y = if up {
                    Edge::Start(Offset::ZERO)
                } else {
                    Edge::End(Offset::ZERO)
                };
                let button = scroll_button(select, up)
                    .node_ref(if up { top } else { bottom })
                    .background(theme.bind_ink(Tone::role(ColorRole::Popover)))
                    .dormant(move || {
                        if up {
                            !select.can_scroll().0
                        } else {
                            !select.can_scroll().1
                        }
                    });
                lay.overlay(Anchor { y, ..Anchor::FILL }, button);
            }
        })
        .min_height(0.0)
        .flex_shrink(1.0)
    } else {
        list
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding(move || design.menu_panel_padding())
        .provide_content(theme.bind_text(move || design.text().item))
        .min_height(0.0)
        .flex_shrink(1.0)
        .child(viewport)
}

fn content_tree<M: SelectModel>(s: &SelectHandle<M>, root: Div, items: Div, aligned: bool) -> Element {
    let s = *s;
    let root = if aligned {
        root.child(items)
    } else {
        let control = |up| {
            show(
                move || s.is_open() && if up { s.can_scroll().0 } else { s.can_scroll().1 },
                move || scroll_button(s, up),
            )
        };
        root.child(control(true)).child(items).child(control(false))
    };
    let popper = primitives::select::POPPER.side_offset(4.0).positioning();
    s.content_bound(root, s.positioning(aligned, popper)).into_element()
}

/// Hovering the scroll control scrolls the list an item at a time.
fn scroll_button<M: SelectModel>(s: Select<String, M>, up: bool) -> Div {
    let chevron = if up { Icon::ChevronUp } else { Icon::ChevronDown };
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

/// Builds data descriptions for options, groups, and separators.
pub struct ContentCx<'s, M: SelectModel> {
    brand: Brand<'s>,
    model: std::marker::PhantomData<M>,
}

impl<M: SelectModel> Clone for ContentCx<'_, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: SelectModel> Copy for ContentCx<'_, M> {}

impl<'s, M: SelectModel> ContentCx<'s, M> {
    /// A named group whose heading and options occupy separate display rows.
    #[track_caller]
    pub fn group<L>(
        self,
        label: impl IntoValue<String, L>,
        items: impl for<'g> FnOnce(ContentCx<'g, M>, &mut SelectSlots<'_, 'g, M>),
    ) -> OptionPart<'s> {
        let mut entries = Vec::new();
        items(ContentCx::new(), &mut SelectSlots::new(&mut entries));
        OptionPart {
            brand: self.brand,
            entry: Entry::Group(label.into_value(), entries, std::panic::Location::caller()),
        }
    }

    /// A decorative separator.
    pub fn separator(self) -> OptionPart<'s> {
        OptionPart {
            brand: self.brand,
            entry: Entry::Separator,
        }
    }

    /// An item choosing `value`, named by its fixed or bound `label`.
    pub fn item<L>(self, value: impl Into<String>, label: impl IntoValue<String, L>) -> SelectItem<'s, M> {
        SelectItem {
            cx: self,
            item: Item {
                value: value.into(),
                label: label.into_value(),
                disabled: Value::Fixed(false),
                body: None,
                class: None,
                revision: None,
            },
        }
    }

    fn new() -> Self {
        Self {
            brand: Default::default(),
            model: std::marker::PhantomData,
        }
    }
}

type Body = Rc<dyn Fn() -> Vec<Element>>;

#[derive(Clone)]
struct Item {
    value: String,
    label: Value<String>,
    disabled: Value<bool>,
    body: Option<Body>,
    class: Option<Class>,
    revision: Option<u64>,
}

impl Item {
    fn key(&self) -> gui::ElementKey {
        let Some(revision) = self.revision else {
            return gui::key_of(&self.value);
        };
        content_key((&self.value, revision))
    }
}

fn content_key(value: impl Hash) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[derive(Clone)]
enum Entry {
    Item(Item),
    Group(Value<String>, Vec<Entry>, &'static std::panic::Location<'static>),
    Separator,
    Dynamic(Rc<dyn Fn() -> Vec<Entry>>),
    Branch {
        key: u64,
        changes_body: bool,
        children: Vec<Entry>,
    },
}

#[derive(Clone, Copy, Default)]
struct DescriptionKeys {
    path: Option<u64>,
    variant: Option<u64>,
    item: Option<u64>,
}

impl DescriptionKeys {
    fn branch(self, key: u64, changes_body: bool) -> Self {
        let path = Some(content_key((self.path, key, changes_body)));
        if changes_body {
            Self {
                path,
                variant: Some(content_key((self.variant, key))),
                ..self
            }
        } else {
            Self {
                path,
                item: Some(content_key((self.item, key))),
                ..self
            }
        }
    }

    fn body(self) -> Option<u64> {
        match (self.variant, self.item) {
            (None, None) => None,
            keys => Some(content_key(keys)),
        }
    }
}

enum Row {
    Item { index: usize, group: Option<usize> },
    Label { label: Value<String>, key: gui::ElementKey },
    Separator { group: Option<usize> },
}

#[derive(Default)]
struct Flat {
    items: Vec<Item>,
    rows: Vec<Row>,
    display_rows: Vec<usize>,
}

impl Flat {
    fn new(entries: &[Entry]) -> Self {
        let mut flat = Self::default();
        flat.extend(
            entries,
            None,
            DescriptionKeys::default(),
            &mut gui::hash::Map::default(),
        );
        flat
    }

    fn extend(
        &mut self,
        entries: &[Entry],
        group: Option<usize>,
        keys: DescriptionKeys,
        headings: &mut gui::hash::Map<u64, u64>,
    ) {
        for entry in entries {
            match entry {
                Entry::Item(item) => {
                    let index = self.items.len();
                    self.display_rows.push(self.rows.len());
                    let mut item = item.clone();
                    if item.body.is_some() {
                        item.revision = keys.body();
                    }
                    self.items.push(item);
                    self.rows.push(Row::Item { index, group });
                }
                Entry::Group(label, children, site) => {
                    let heading = self.rows.len();
                    let fixed = match label {
                        Value::Fixed(label) => Some(label.as_str()),
                        Value::Bound(_) => None,
                    };
                    let base = content_key((
                        "select-heading",
                        keys.path,
                        site.file(),
                        site.line(),
                        site.column(),
                        fixed,
                    ));
                    let occurrence = headings.entry(base).or_default();
                    let key = content_key((base, *occurrence));
                    *occurrence = occurrence.saturating_add(1);
                    self.rows.push(Row::Label {
                        label: label.clone(),
                        key,
                    });
                    // A record outside this boundary describes the group.
                    // The body follows its own record key and explicit variants.
                    self.extend(
                        children,
                        Some(heading),
                        DescriptionKeys { item: None, ..keys },
                        headings,
                    );
                }
                Entry::Separator => self.rows.push(Row::Separator { group }),
                Entry::Dynamic(describe) => {
                    self.extend(&describe(), group, keys, headings);
                }
                Entry::Branch {
                    key,
                    changes_body,
                    children,
                } => {
                    self.extend(children, group, keys.branch(*key, *changes_body), headings);
                }
            }
        }
    }

    fn row(&self, row: ListRow) -> Option<&Row> {
        self.rows.get(usize::try_from(row.index_untracked()).ok()?)
    }

    fn heading(&self, row: usize) -> Option<Value<String>> {
        match self.rows.get(row)? {
            Row::Label { label, .. } => Some(label.clone()),
            Row::Item { .. } | Row::Separator { .. } => None,
        }
    }

    fn key(&self, row: u64) -> gui::ElementKey {
        match usize::try_from(row).ok().and_then(|i| self.rows.get(i)) {
            Some(Row::Item { index, .. }) => self.items.get(*index).map_or(row, |item| item.key()),
            Some(Row::Label { key, .. }) => *key,
            Some(Row::Separator { .. }) => gui::key_of(&format!("select-separator/{row}")),
            None => row,
        }
    }
}

impl Items for Flat {
    fn len(&self) -> usize {
        self.items.len()
    }

    fn availability(&self, index: usize) -> Availability {
        let disabled = self.items.get(index).is_none_or(|item| match &item.disabled {
            Value::Fixed(disabled) => *disabled,
            Value::Bound(read) => read(),
        });
        Availability::from_disabled(disabled)
    }

    fn label(&self, index: usize) -> Cow<'_, str> {
        match self.items.get(index).map(|item| &item.label) {
            Some(Value::Fixed(label)) => Cow::Borrowed(label),
            Some(Value::Bound(read)) => Cow::Owned(read()),
            None => Cow::Borrowed(""),
        }
    }
}

impl Options<String> for Flat {
    fn value(&self, index: usize) -> Option<String> {
        self.items.get(index).map(|item| item.value.clone())
    }

    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row_of_item(&self, index: usize) -> Option<usize> {
        self.display_rows.get(index).copied()
    }

    fn item_at_row(&self, row: usize) -> Option<usize> {
        match self.rows.get(row)? {
            Row::Item { index, .. } => Some(*index),
            Row::Label { .. } | Row::Separator { .. } => None,
        }
    }

    fn heading_of_row(&self, row: usize) -> Option<usize> {
        match self.rows.get(row)? {
            Row::Label { .. } => Some(row),
            Row::Item { group, .. } | Row::Separator { group } => *group,
        }
    }
}

#[derive(Clone)]
struct Snapshot(Rc<Flat>);

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Collects descriptions for this popup or group.
pub struct SelectSlots<'lay, 's, M: SelectModel> {
    entries: &'lay mut Vec<Entry>,
    cx: ContentCx<'s, M>,
}

impl<'s, M: SelectModel> SelectSlots<'_, 's, M> {
    fn new(entries: &mut Vec<Entry>) -> SelectSlots<'_, 's, M> {
        SelectSlots {
            entries,
            cx: ContentCx::new(),
        }
    }

    /// Append a description.
    pub fn push(&mut self, item: OptionPart<'s>) {
        let _ = item.brand;
        self.entries.push(item.entry);
    }

    /// Read conditional descriptions when collecting the data.
    pub fn show(
        &mut self,
        when: impl Fn() -> bool + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>) + 'static,
    ) {
        self.describe(move |slots| {
            if when() {
                view(slots.cx, slots);
            }
        });
    }

    /// Describe keyed data. Each record describes rows, without building elements.
    /// Include a content variant in the key if it changes a row's custom body.
    pub fn each<V, K>(
        &mut self,
        items: impl Fn() -> Vec<V> + 'static,
        key: impl Fn(&V) -> K + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>, SelectRow<V, K>) + 'static,
    ) where
        V: Clone + 'static,
        K: Clone + Hash + 'static,
    {
        self.describe(move |slots| {
            for item in items() {
                let key = key(&item);
                slots.branch(content_key(&key), false, |slots| {
                    view(slots.cx, slots, SelectRow { item, key })
                });
            }
        });
    }

    /// Collect descriptions for the current key. Changing the key updates custom row bodies.
    pub fn dynamic<K: Hash + 'static>(
        &mut self,
        which: impl Fn() -> K + 'static,
        view: impl for<'r> Fn(ContentCx<'r, M>, &mut SelectSlots<'_, 'r, M>, &K) + 'static,
    ) {
        self.describe(move |slots| {
            let key = which();
            slots.branch(content_key(&key), true, |slots| view(slots.cx, slots, &key));
        });
    }

    fn branch(&mut self, key: u64, changes_body: bool, view: impl FnOnce(&mut SelectSlots<'_, '_, M>)) {
        let mut entries = Vec::new();
        view(&mut SelectSlots::new(&mut entries));
        self.entries.push(Entry::Branch {
            key,
            changes_body,
            children: entries,
        });
    }

    fn describe(&mut self, view: impl for<'r> Fn(&mut SelectSlots<'_, 'r, M>) + 'static) {
        self.entries.push(Entry::Dynamic(Rc::new(move || {
            let mut entries = Vec::new();
            view(&mut SelectSlots::new(&mut entries));
            entries
        })));
    }
}

/// An item from the data snapshot passed to [`SelectSlots::each`].
pub struct SelectRow<V, K> {
    item: V,
    key: K,
}

impl<V: Clone, K: Clone> SelectRow<V, K> {
    /// The supplied data key.
    pub fn key(&self) -> K {
        self.key.clone()
    }

    /// The supplied data item.
    pub fn item(&self) -> V {
        self.item.clone()
    }

    /// The item is already a snapshot and its read creates no dependency.
    pub fn item_untracked(&self) -> V {
        self.item()
    }
}

fn group_label(label: impl Fn() -> String + 'static) -> Div {
    let th = use_theme();
    let design = use_design();
    div()
        .named("select-label")
        .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .padding_x(move || design.menu_row_padding()[0])
        .padding_y(move || design.select().label_y)
        .text_size(12.0)
        .line_height(16.0)
        .child(text_bound(label))
}

fn read_label(label: Value<String>) -> String {
    match label {
        Value::Fixed(text) => text,
        Value::Bound(read) => read(),
    }
}

/// An option description. Call [`Self::finish`] to place it in its viewport or group.
#[must_use]
pub struct SelectItem<'s, M: SelectModel> {
    cx: ContentCx<'s, M>,
    item: Item,
}

impl<'s, M: SelectModel> SelectItem<'s, M> {
    /// Not usable: a value or a closure read from the data source.
    pub fn disabled<K>(mut self, disabled: impl IntoValue<bool, K>) -> Self {
        self.item.disabled = disabled.into_value();
        self
    }

    /// Build the row's additional children once per mount.
    pub fn body(mut self, build: impl Fn() -> Vec<Element> + 'static) -> Self {
        self.item.body = Some(Rc::new(build));
        self
    }

    /// Classes after the item's own, its highlight included.
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.item.class = Some(Rc::new(f));
        self
    }

    /// Pass the option description to its group or viewport.
    pub fn finish(self) -> OptionPart<'s> {
        OptionPart {
            brand: self.cx.brand,
            entry: Entry::Item(self.item),
        }
    }
}

fn row_item<M: SelectModel>(select: SelectHandle<M>, row: ListRow) -> Option<(Rc<dyn Options<String>>, usize)> {
    let options = select.options()?;
    let index = options.item_at_row(usize::try_from(row.index()).ok()?)?;
    Some((options, index))
}

fn item_row<M: SelectModel>(
    s: SelectHandle<M>,
    position: SelectPosition,
    row: ListRow,
    value: String,
    children: Vec<Element>,
    decorate: impl FnOnce(Div) -> Div,
) -> Div {
    let th = use_theme();
    let design = use_design();
    let label = move || row_item(s, row).map_or_else(String::new, |(o, i)| o.label(i).into_owned());
    let i = gui::Interaction::new();
    let lit = {
        let v = value.clone();
        move || s.is_highlighted(&v) || i.touched()
    };
    let color_lit = lit.clone();
    let d = menu_row(MenuItem::default())
        .interaction(i)
        .provide_content(gui::style::ContentStyle::default())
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
        .radius(move || th.corner(design.menu_row_corner()))
        .background(move || lit().then(|| th.color(ColorRole::Accent)))
        .text_color(move || color_lit().then(|| th.color(ColorRole::AccentForeground)))
        .opacity(move || {
            if row_item(s, row).is_some_and(|(o, i)| !o.availability(i).actionable()) {
                0.5
            } else {
                1.0
            }
        });
    let chosen = value.clone();
    let item_text = text_bound(label).named("select-item-text");
    let item_text = if position == SelectPosition::ItemAligned {
        item_text.node_ref(s.alignment_part(&value))
    } else {
        item_text
    };
    let d = d
        .named("select-item")
        .width(pct(100.0))
        .aria_label(label)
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
    s.option(decorate(d), row, value)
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
                .walk()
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
        let (few, many) = (counts(1_000), counts(10_000));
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
        let part = |scene: &Scenario, name| scene.last().walk().find(|n| n.name == Some(name)).unwrap().clone();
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
    fn item_aligned_select_reopen_follows_the_new_value() {
        let selected = Signal::new(Some(String::from("b")));
        let open = Signal::new(true);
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
                        .open(open)
                        .width(180.0),
                    )
                    .into_element()
            },
            480,
            360,
            1.0,
        )
        .expect("scenario");
        let assert_aligned = |s: &Scenario, ordinal| {
            let bounds = |name, at| {
                s.last()
                    .walk()
                    .filter(|n| n.name == Some(name) && !n.look.invisible)
                    .nth(at)
                    .expect("shown part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let item = bounds("select-item-text", ordinal);
            let trigger = bounds("select-trigger", 0);
            assert!(
                (item.x - bounds("select-value", 0).x).abs() < 0.5,
                "option {ordinal} left edge"
            );
            assert!(
                (item.y + item.height / 2.0 - trigger.y - trigger.height / 2.0).abs() < 0.5,
                "option {ordinal} vertical centre"
            );
        };
        s.settle().expect("open on b");
        assert_aligned(&s, 1);
        s.act("change value while the list is open", || {
            selected.set(Some("a".to_owned()))
        });
        s.settle().expect("keep the open position");
        assert_aligned(&s, 1);
        s.act("close", || open.set(false));
        s.settle().expect("closed");
        s.act("reopen", || open.set(true));
        s.frame("first frame with a aligned").expect("reopened");
        assert_aligned(&s, 0);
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
                                        .map(|v| c.item(v, v.to_uppercase()).body(|| vec![probe()]).finish())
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
                .walk()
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
        let heading = Signal::new("Fruits");
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        select(Bind::<Option<String>>::default(), move |cx| {
                            vec![
                                cx.value("Pick"),
                                cx.content_layout(move |c, slots| {
                                    slots.dynamic(
                                        move || heading.get(),
                                        move |c, slots, name| {
                                            slots.push(c.group(*name, |_, r| {
                                                r.each(
                                                    move || fruit.get(),
                                                    |v| *v,
                                                    |g, r, row| {
                                                        r.push(g.item(row.key(), row.key()).finish());
                                                        r.push(g.separator());
                                                    },
                                                );
                                            }));
                                        },
                                    );
                                    slots.push(c.separator());
                                    slots.push(c.group("Vegetables", |g, r| r.push(g.item("leek", "Leek").finish())));
                                    slots.push(c.group("Grains", |g, r| r.push(g.item("oats", "Oats").finish())));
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
        s.act("rename the mounted group and insert an option", || {
            heading.set("Orchard");
            fruit.set(vec!["Pear", "Apple"]);
        });
        s.settle().expect("settled");
        assert!(
            s.last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Pear").is_some())
                .is_some()
        );
        assert_eq!(
            s.last()
                .walk()
                .filter(|node| node.name == Some("select-separator"))
                .count(),
            3,
            "one separator for each keyed fruit and one between the groups"
        );
        let mut ts = gui::text::TextSystem::new();
        let tree = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "w", &mut ts);
        let nodes: gui::hash::Map<_, _> = tree.nodes.iter().cloned().collect();
        let groups: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == gui::Role::Group)
            .collect();
        assert_eq!(groups.len(), 3, "all groups are told");
        for (name, group) in [
            ("Apple", "Orchard"),
            ("Pear", "Orchard"),
            ("Leek", "Vegetables"),
            ("Oats", "Grains"),
        ] {
            let (id, _) = nodes
                .iter()
                .find(|(_, n)| n.role() == gui::Role::ListBoxOption && n.label() == Some(name))
                .expect("option");
            assert!(
                enclosing_group(&tree, *id).and_then(accesskit::Node::label) == Some(group),
                "{name} belongs to group {group}"
            );
        }
        assert!(
            !tree.nodes.iter().any(|(_, n)| n.role() == gui::Role::Splitter),
            "the separator is hidden from assistive technology"
        );
    }

    #[test]
    fn a_keyed_select_body_moves_between_groups_without_remounting() {
        let moved = Signal::new(false);
        let reverse = Signal::new(false);
        PROBES.set((0, 0));
        let mut scene = Scenario::measuring(
            move || {
                select(Bind::<Option<String>>::default(), move |cx| {
                    vec![
                        cx.value("Choose"),
                        cx.content_layout(move |_, slots| {
                            slots.dynamic(
                                || (),
                                move |c, slots, ()| {
                                    let mut groups = [(false, "First"), (true, "Second")];
                                    if reverse.get() {
                                        groups.reverse();
                                    }
                                    for (destination, name) in groups {
                                        slots.push(c.group(name, |c, rows| {
                                            if destination {
                                                rows.push(c.item("stay", "Stay").finish());
                                            }
                                            rows.each(
                                                move || {
                                                    if moved.get() == destination {
                                                        vec!["moving"]
                                                    } else {
                                                        vec![]
                                                    }
                                                },
                                                |v| *v,
                                                |c, rows, row| {
                                                    rows.push(
                                                        c.item(row.key(), "Moving").body(|| vec![probe()]).finish(),
                                                    )
                                                },
                                            );
                                        }));
                                    }
                                },
                            );
                        })
                        .finish(),
                    ]
                })
                .default_open(true)
                .width(180.0)
            },
            400,
            300,
            1.0,
        )
        .unwrap();
        let mut group_ids = None;
        for (destination, reordered, expected) in [
            (false, false, "First"),
            (true, false, "Second"),
            (true, true, "Second"),
            (false, true, "First"),
        ] {
            scene.act("edit the group order and move the keyed option", || {
                moved.set(destination);
                reverse.set(reordered);
            });
            scene.settle().unwrap();
            assert_eq!(PROBES.get(), (1, 0));
            let tree = gui::access::tree(scene.last(), None, 1.0, "w", &mut gui::text::TextSystem::new());
            let (id, _) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.role() == gui::Role::ListBoxOption && n.label() == Some("Moving"))
                .unwrap();
            assert_eq!(
                enclosing_group(&tree, *id).and_then(accesskit::Node::label),
                Some(expected)
            );
            let ids = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == gui::Role::Group)
                .map(|(id, group)| (group.label().unwrap().to_owned(), *id))
                .collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(&ids, group_ids.get_or_insert_with(|| ids.clone()));
        }
    }

    #[test]
    fn changing_a_dynamic_select_body_keeps_unchanged_rows_mounted() {
        let organic = Signal::new(false);
        PROBES.set((0, 0));
        let mut scene = Scenario::measuring(
            move || {
                select(Bind::<Option<String>>::default(), move |cx| {
                    vec![
                        cx.value("Choose"),
                        cx.content_layout(move |_, slots| {
                            slots.dynamic(
                                move || organic.get(),
                                |c, slots, organic| {
                                    let kind = if *organic { "Organic" } else { "Plain" };
                                    slots.push(
                                        c.item("apple", "Apple")
                                            .body(move || vec![text(kind).into_element()])
                                            .finish(),
                                    );
                                },
                            );
                            slots.dynamic(
                                || (),
                                |c, slots, ()| {
                                    slots.push(c.item("pear", "Pear").body(|| vec![probe()]).finish());
                                },
                            );
                        })
                        .finish(),
                    ]
                })
                .default_open(true)
                .width(180.0)
                .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("select");
        scene.settle().expect("open");
        assert!(
            scene
                .last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Plain").is_some())
                .is_some()
        );
        let pear = scene
            .last()
            .walk()
            .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Pear").is_some())
            .expect("pear")
            .id;
        let probes = PROBES.get();
        scene.act("change the apple's body", || organic.set(true));
        scene.settle().expect("changed");
        assert!(
            scene
                .last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Organic").is_some())
                .is_some()
        );
        assert!(
            scene
                .last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Plain").is_some())
                .is_none()
        );
        assert_eq!(
            scene
                .last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), "Pear").is_some())
                .expect("pear")
                .id,
            pear
        );
        assert_eq!(PROBES.get(), probes);
        let mut text = gui::text::TextSystem::new();
        let focus = scene.read(gui::focus::focused);
        let tree = gui::access::tree(scene.last(), focus, 1.0, "w", &mut text);
        let (_, list) = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .expect("listbox focus");
        assert_eq!(list.role(), gui::Role::ListBox);
        let apple = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == gui::Role::ListBoxOption && node.label() == Some("Apple"))
            .expect("updated apple option");
        assert_eq!(list.active_descendant(), Some(apple.0));
    }

    fn enclosing_group(tree: &accesskit::TreeUpdate, mut id: accesskit::NodeId) -> Option<&accesskit::Node> {
        loop {
            let (parent, node) = tree.nodes.iter().find(|(_, node)| node.children().contains(&id))?;
            if node.role() == gui::Role::Group {
                return Some(node);
            }
            id = *parent;
        }
    }

    fn grouped_select(open: Signal<bool>) -> Scenario {
        Scenario::measuring(
            move || {
                select(Bind::<Option<String>>::default(), |cx| {
                    vec![
                        cx.value("Choose"),
                        cx.content(|c| {
                            [
                                ("Fruit", 0..3_333),
                                ("Vegetables", 3_333..6_666),
                                ("Wildlife", 6_666..10_000),
                            ]
                            .into_iter()
                            .map(|(name, range)| {
                                c.group(name, |g, rows| {
                                    for i in range {
                                        let label = match i {
                                            0 => "Apple".to_owned(),
                                            8_000 | 8_001 => "Zebra".to_owned(),
                                            _ => format!("Option {i}"),
                                        };
                                        rows.push(g.item(format!("v{i}"), label).finish());
                                    }
                                })
                            })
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
        .expect("select")
    }

    fn active_set_position(s: &mut Scenario) -> Option<usize> {
        let mut text = gui::text::TextSystem::new();
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut text);
        let (_, list) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).expect("focus");
        assert_eq!(list.role(), gui::Role::ListBox);
        let active = list.active_descendant().expect("active descendant");
        let (_, item) = tree.nodes.iter().find(|(id, _)| *id == active).expect("mounted option");
        assert_eq!(item.size_of_set(), Some(10_000));
        let position = item.position_in_set()?;
        let expected_group = match position {
            0..3_333 => "Fruit",
            3_333..6_666 => "Vegetables",
            _ => "Wildlife",
        };
        let group = enclosing_group(&tree, active).expect("option's group");
        assert_eq!(group.label(), Some(expected_group));
        assert_eq!(group.size_of_set(), None);
        assert!(item.described_by().is_empty());
        Some(position)
    }

    #[test]
    fn a_large_select_reveals_unmounted_options_and_tells_the_whole_set() {
        let open = Signal::new(false);
        let mut scene = grouped_select(open);
        scene.settle().expect("closed");
        scene.act("open", || open.set(true));
        scene.settle().expect("open");
        assert_eq!(active_set_position(&mut scene), Some(0));
    }

    #[test]
    fn a_large_select_reveals_unmounted_options_by_key_and_typeahead() {
        use gui::events::NamedKey;

        let open = Signal::new(true);
        let mut scene = grouped_select(open);
        scene.settle().expect("open");
        assert!(scene.last().walk().filter(|n| n.name == Some("select-item")).count() < 60);
        for (key, position) in [(NamedKey::End, 9_999), (NamedKey::Home, 0), (NamedKey::PageDown, 9_999)] {
            scene.press(key, Default::default());
            scene.settle().expect("navigated");
            assert_eq!(active_set_position(&mut scene), Some(position));
        }
        for position in [8_000, 8_001] {
            scene.type_text("z");
            scene.settle().expect("typed");
            assert_eq!(active_set_position(&mut scene), Some(position));
        }
        scene.press(NamedKey::Home, Default::default());
        scene.act("close after crossing groups", || open.set(false));
        scene.settle().expect("closed");
        let tree = gui::access::tree(scene.last(), None, 1.0, "w", &mut gui::text::TextSystem::new());
        assert!(tree.nodes.iter().all(|(_, node)| node.role() != gui::Role::Group));
    }

    #[test]
    fn releasing_the_opening_press_on_a_scroll_overlay_keeps_the_select_open() {
        use gui::window::Input;

        let open = Signal::new(false);
        let mut scene = Scenario::measuring(
            move || {
                div()
                    .padding_top(100.0)
                    .child(
                        select(Bind::<Option<String>>::default(), |cx| {
                            vec![
                                cx.value("Choose"),
                                cx.content(|c| {
                                    (0..100)
                                        .map(|i| c.item(format!("v{i}"), format!("Option {i}")).finish())
                                        .collect()
                                })
                                .position(SelectPosition::ItemAligned)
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
        .expect("select");
        scene.settle().expect("closed");
        let trigger = visible_select_bounds(&scene, "select-trigger");
        let (x, y) = (trigger.x + trigger.width / 2.0, trigger.y + trigger.height / 2.0);
        scene.hover(x, y);
        scene.send(Input::MouseDown { x, y });
        scene.frame("open at the list start").expect("open");
        let viewport = visible_select_bounds(&scene, "select-viewport");
        assert!(viewport.height > 24.0, "the viewport contains options");
        let down = visible_select_bounds(&scene, "select-scroll-button");
        assert_eq!(down.y + down.height, viewport.y + viewport.height);
        let (x, y) = (down.x + down.width / 2.0, down.y + down.height / 2.0);
        scene.hover(x, y);
        scene.send(Input::MouseUp { x, y });
        scene.settle().expect("released over the scroll button");
        assert!(open.get_untracked(), "the covered option was not picked");
        assert_eq!(visible_select_bounds(&scene, "select-viewport"), viewport);
    }

    #[test]
    fn select_rejects_a_pick_answer_after_the_data_changes_mid_key() {
        use gui::events::NamedKey;
        use primitives::listbox::{Pick, options_fn};

        for dispose in [false, true] {
            let selected = Signal::new(None::<String>);
            let replaced = Signal::new(false);
            let alive = Signal::new(true);
            let mut scene = Scenario::measuring(
                move || {
                    show(
                        move || alive.get(),
                        move || {
                            select(selected, move |cx| {
                                cx.primitive().on_pick(move |value: String| {
                                    assert_eq!(value, "old");
                                    replaced.set(true);
                                    if dispose {
                                        alive.set(false);
                                    }
                                    Pick::Allow
                                });
                                let name = move || if replaced.get() { "replacement" } else { "old" };
                                let source: Rc<dyn Options<String>> = Rc::new(options_fn(
                                    1,
                                    |_| Availability::Enabled,
                                    move |_| name().into(),
                                    move |_| Some(name().to_owned()),
                                ));
                                vec![
                                    cx.value("Choose"),
                                    cx.content_indexed(move || Rc::clone(&source), |_| Vec::new()).finish(),
                                ]
                            })
                            .default_open(true)
                        },
                    )
                    .into_element()
                },
                400,
                300,
                1.0,
            )
            .expect("select");
            scene.settle().expect("open");
            scene.press(NamedKey::Enter, Default::default());
            scene.settle().expect("settled");
            assert!(replaced.get_untracked());
            assert_eq!(selected.get_untracked(), None);
            assert_eq!(scene.open_layers().is_empty(), dispose);
        }
    }

    #[test]
    fn seeded_select_edits_keep_the_current_value_and_full_set() {
        use gui::events::NamedKey;

        let initial = || (0..150_u32).map(|i| (i, false)).collect::<Vec<_>>();
        let rows = Signal::new(initial());
        let open = Signal::new(true);
        let mut scene = Scenario::measuring(
            move || {
                select(Bind::<Option<String>>::default(), move |cx| {
                    vec![
                        cx.value("Choose"),
                        cx.content(move |c| {
                            vec![c.group("Numbers", |_, slots| {
                                slots.each(
                                    move || rows.get(),
                                    |&(value, _)| value,
                                    |c, slots, row| {
                                        let (value, disabled) = row.item();
                                        let label = value.to_string();
                                        slots.push(c.item(label.clone(), label).disabled(disabled).finish());
                                    },
                                );
                            })]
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
        .expect("select");
        scene.act("seed Select edits", || gui::random::seed(253));
        scene.settle().expect("open");
        let mut expected = Some(0);
        let mut text = gui::text::TextSystem::new();
        for turn in 0..24_u32 {
            let edit = (u64::from(turn) + scene.read(|| gui::random::below(6))) % 6;
            match edit {
                0 => scene.act("insert above the highlight", || {
                    rows.update(|r| r.insert(0, (200 + turn, false)))
                }),
                1 => scene.act("splice out an option", || {
                    rows.update(|r| r.retain(|(v, _)| Some(*v) != expected))
                }),
                2 => scene.act("disable the highlight", || {
                    rows.update(|r| {
                        if let Some((_, disabled)) = r.iter_mut().find(|(v, _)| Some(*v) == expected) {
                            *disabled = true;
                        }
                    })
                }),
                3 => scene.act("replace the source", || rows.set(initial())),
                4 => {
                    let was_open = open.get_untracked();
                    scene.act("toggle the popup", || open.set(!was_open));
                    if !was_open {
                        expected = rows
                            .get_untracked()
                            .iter()
                            .find(|(_, disabled)| !disabled)
                            .map(|&(v, _)| v);
                    }
                }
                _ => scene
                    .resize(400, if turn.is_multiple_of(2) { 360 } else { 300 })
                    .expect("resize"),
            }
            scene.settle().expect("apply edit");
            let data = rows.get_untracked();
            if !open.get_untracked() {
                assert!(scene.open_layers().is_empty());
                continue;
            }
            expected = expected.filter(|v| data.contains(&(*v, false)));
            let focus = scene.read(gui::focus::focused);
            let a11y = gui::access::tree(scene.last(), focus, 1.0, "w", &mut text);
            let list = a11y
                .nodes
                .iter()
                .find(|(_, node)| node.role() == gui::Role::ListBox)
                .expect("list");
            let active = list
                .1
                .active_descendant()
                .and_then(|id| a11y.nodes.iter().find(|(node, _)| *node == id));
            assert_eq!(
                active
                    .and_then(|(_, node)| node.label())
                    .and_then(|v| v.parse::<u32>().ok()),
                expected
            );
            // Issue 680 can leave a waking row's rank on its wrapper.
            for (id, node) in a11y
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == gui::Role::ListBoxOption)
            {
                let ranked = if node.position_in_set().is_some() {
                    node
                } else {
                    let (_, wrapper) = a11y
                        .nodes
                        .iter()
                        .find(|(_, parent)| parent.children().contains(id))
                        .expect("virtual row wrapper");
                    wrapper
                };
                let rank = ranked.position_in_set().expect("full set position");
                assert_eq!(ranked.size_of_set(), Some(data.len()));
                let value = node.label().and_then(|v| v.parse::<u32>().ok());
                assert_eq!(value, data.get(rank).map(|&(v, _)| v));
            }
            if turn.is_multiple_of(3) {
                scene.press(NamedKey::End, Default::default());
                scene.settle().expect("go to the last enabled option");
                expected = data.iter().rfind(|(_, disabled)| !disabled).map(|&(v, _)| v);
            }
        }
    }

    #[test]
    fn item_aligned_select_lines_up_row_nine_thousand() {
        for grouped in [false, true] {
            assert_item_aligned_on_open(9000, grouped, false, 1.0);
        }
    }

    #[test]
    fn item_aligned_select_lines_up_first_and_last_at_frame_zero() {
        for row in [0, 9999] {
            assert_item_aligned_on_open(row, false, false, 1.0);
        }
    }

    #[test]
    fn item_aligned_select_measures_mixed_heights_at_frame_zero() {
        for scale in [0.75, 1.0, 2.0] {
            assert_item_aligned_on_open(9000, false, true, scale);
        }
    }

    fn keyboard_select(position: SelectPosition, open: Signal<bool>) -> Scenario {
        Scenario::measuring(
            move || {
                div()
                    .padding_top(100.0)
                    .padding_left(60.0)
                    .child(
                        select(Bind::default_value(Some("v500".to_owned())), move |cx| {
                            vec![
                                cx.value("Choose"),
                                cx.content(|c| {
                                    (0..1000)
                                        .map(|i| {
                                            let label = if i == 900 {
                                                "Zebra".to_owned()
                                            } else {
                                                format!("Option {i}")
                                            };
                                            c.item(format!("v{i}"), label).finish()
                                        })
                                        .collect()
                                })
                                .position(position)
                                .finish(),
                            ]
                        })
                        .open(open)
                        .width(180.0),
                    )
                    .into_element()
            },
            480,
            360,
            1.0,
        )
        .expect("select")
    }

    fn open_keyboard_select(scene: &mut Scenario, open: Signal<bool>) {
        scene.settle().expect("closed");
        scene.act("open", || open.set(true));
        scene.frame("first open frame").expect("open");
    }

    #[test]
    fn item_aligned_select_reopens_at_its_value_after_end() {
        let open = Signal::new(false);
        let mut scene = keyboard_select(SelectPosition::ItemAligned, open);
        open_keyboard_select(&mut scene, open);
        scene.press(gui::events::NamedKey::End, Default::default());
        scene.settle().expect("at the end");
        assert_keyboard_option_visible(&scene, "Option 999");
        assert!(!scene.last().walk().any(|node| {
            node.name == Some("select-item-text")
                && gui::inspect::find_text(std::slice::from_ref(node), "Option 500").is_some()
        }));
        scene.act("close", || open.set(false));
        scene.settle().expect("closed");
        scene.act("reopen at the same selection", || open.set(true));
        scene.frame("first reopened frame").expect("reopened");
        let item = aligned_option_bounds(&scene, 500);
        let value = visible_select_bounds(&scene, "select-value");
        assert!(
            (item.y + item.height / 2.0 - value.y - value.height / 2.0).abs() < 1.0,
            "{item:?} vs {value:?}"
        );
    }

    fn assert_typeahead_reveals_the_option(position: SelectPosition) {
        use gui::events::NamedKey;

        let open = Signal::new(false);
        let mut scene = keyboard_select(position, open);
        open_keyboard_select(&mut scene, open);
        scene.type_text("z");
        scene.settle().expect("typeahead moved the highlight");
        assert_keyboard_option_visible(&scene, "Zebra");
        scene.press(NamedKey::ArrowDown, Default::default());
        scene.settle().expect("moved down");
        assert_keyboard_option_visible(&scene, "Option 901");
        scene.press(NamedKey::PageDown, Default::default());
        scene.settle().expect("at the end");
        assert_keyboard_option_visible(&scene, "Option 999");

        scene.wait(std::time::Duration::from_millis(1001));
        scene.type_text("z");
        scene.settle().expect("typeahead moved up");
        assert_keyboard_option_visible(&scene, "Zebra");
        scene.press(NamedKey::ArrowUp, Default::default());
        scene.settle().expect("moved up");
        assert_keyboard_option_visible(&scene, "Option 899");
        scene.press(NamedKey::PageUp, Default::default());
        scene.settle().expect("at the start");
        assert_keyboard_option_visible(&scene, "Option 0");

        scene.wait(std::time::Duration::from_millis(1001));
        scene.type_text("z");
        scene.settle().expect("typeahead from the start");
        assert_keyboard_option_visible(&scene, "Zebra");
    }

    fn assert_keyboard_option_visible(scene: &Scenario, label: &str) {
        let frame = scene.last();
        let item = frame
            .walk()
            .filter(|n| n.name == Some("select-item-text") && !n.look.invisible)
            .find(|n| gui::inspect::find_text(std::slice::from_ref(*n), label).is_some())
            .expect("built highlighted option");
        let item = gui::testing::window_bounds(frame, item);
        let viewport = visible_select_bounds(scene, "select-viewport");
        assert!(
            item.y >= viewport.y && item.bottom() <= viewport.bottom(),
            "{label} at {item:?}, viewport {viewport:?}"
        );
        for button in scene
            .last()
            .walk()
            .filter(|n| n.name == Some("select-scroll-button") && !n.look.invisible)
        {
            let button = button.bounds(gui::inspect::OUTSIDE);
            assert!(
                item.y >= button.bottom() || item.bottom() <= button.y,
                "{label} at {item:?} under {button:?}"
            );
        }
    }

    #[test]
    fn select_typeahead_reveals_the_popper_option() {
        assert_typeahead_reveals_the_option(SelectPosition::Popper);
    }

    #[test]
    fn select_typeahead_reveals_the_item_aligned_option() {
        assert_typeahead_reveals_the_option(SelectPosition::ItemAligned);
    }

    #[test]
    fn item_aligned_select_scrolls_when_hovering_the_up_button() {
        let open = Signal::new(false);
        let mut scene = keyboard_select(SelectPosition::ItemAligned, open);
        open_keyboard_select(&mut scene, open);
        let item = aligned_option_bounds(&scene, 500);
        let up = visible_select_bounds(&scene, "select-scroll-button");
        scene.hover(up.x + up.width / 2.0, up.y + up.height / 2.0);
        scene.settle().expect("hover scroll");
        scene.wait(std::time::Duration::from_millis(55));
        scene.settle().expect("hover timer ran");
        assert!(aligned_option_bounds(&scene, 500).y > item.y);
    }

    #[test]
    fn item_aligned_select_keeps_the_anchor_clear_of_the_top_scroll_overlay() {
        let scene = item_aligned_opening(9000, false, false, 1.0, 0.0);
        let item = aligned_option_bounds(&scene, 9000);
        let up = visible_select_bounds(&scene, "select-scroll-button");
        assert!(
            item.y >= up.y + up.height,
            "anchor {item:?} under scroll overlay {up:?}"
        );
    }

    #[test]
    fn item_aligned_select_keeps_the_anchor_clear_of_the_bottom_scroll_overlay() {
        let scene = item_aligned_opening(9000, false, false, 1.0, 324.0);
        let item = aligned_option_bounds(&scene, 9000);
        let viewport = visible_select_bounds(&scene, "select-viewport");
        let down = scene
            .last()
            .walk()
            .rfind(|n| n.name == Some("select-scroll-button") && !n.look.invisible)
            .expect("visible down button")
            .bounds(gui::inspect::OUTSIDE);
        assert_eq!(down.bottom(), viewport.bottom());
        assert!(item.bottom() <= down.y, "anchor {item:?} under scroll overlay {down:?}");
    }

    #[test]
    fn item_aligned_select_clears_the_resized_overlay_on_opening() {
        let open = Signal::new(false);
        let icon_size = Signal::new(16.0);
        let mut scene = item_aligned_scene(9000, false, false, 1.0, 0.0, open, Some(icon_size));
        scene.settle().expect("closed");
        scene.act("resize the icon and open", || {
            icon_size.set(44.0);
            open.set(true);
        });
        scene.frame("first open frame").expect("placed");
        let item = aligned_option_bounds(&scene, 9000);
        let up = visible_select_bounds(&scene, "select-scroll-button");
        assert_eq!(up.height, 52.0);
        assert!(item.y >= up.bottom(), "anchor {item:?} under scroll overlay {up:?}");
    }

    fn visible_select_bounds(scene: &Scenario, name: &str) -> gui::Bounds {
        scene
            .last()
            .walk()
            .find(|n| n.name == Some(name) && !n.look.invisible)
            .expect("visible select part")
            .bounds(gui::inspect::OUTSIDE)
    }

    fn aligned_option_bounds(scene: &Scenario, row: usize) -> gui::Bounds {
        let label = format!("Option {row}");
        let frame = scene.last();
        let item = frame
            .walk()
            .filter(|n| n.name == Some("select-item-text") && !n.look.invisible)
            .find(|n| gui::inspect::find_text(std::slice::from_ref(*n), &label).is_some())
            .expect("visible anchor in the opening frame");
        gui::testing::window_bounds(frame, item)
    }

    fn assert_item_aligned_on_open(row: usize, grouped: bool, mixed: bool, scale: f32) {
        let scene = item_aligned_opening(row, grouped, mixed, scale, 120.0);
        let item = aligned_option_bounds(&scene, row);
        let value = visible_select_bounds(&scene, "select-value");
        let viewport = visible_select_bounds(&scene, "select-viewport");
        assert!(item.y >= viewport.y && item.y + item.height <= viewport.y + viewport.height);
        assert!(
            (item.y + item.height / 2.0 - value.y - value.height / 2.0).abs() < 1.0 / scale,
            "row={row}, grouped={grouped}, mixed={mixed}, scale={scale}, value={value:?}, anchor={item:?}, viewport={viewport:?}"
        );
    }

    fn item_aligned_opening(row: usize, grouped: bool, mixed: bool, scale: f32, top: f32) -> Scenario {
        let open = Signal::new(false);
        let mut scene = item_aligned_scene(row, grouped, mixed, scale, top, open, None);
        scene.settle().expect("closed");
        scene.act("open", || open.set(true));
        scene.frame("first open frame").expect("placed");
        scene
    }

    fn item_aligned_scene(
        row: usize,
        grouped: bool,
        mixed: bool,
        scale: f32,
        top: f32,
        open: Signal<bool>,
        icon_size: Option<Signal<f32>>,
    ) -> Scenario {
        fn options<'s>(c: ContentCx<'s, Option<String>>, slots: &mut SelectSlots<'_, 's, Option<String>>, mixed: bool) {
            for i in 0..10_000 {
                let mut item = c.item(format!("v{i}"), format!("Option {i}"));
                if mixed {
                    let height = match i {
                        8850..9000 => 2.0,
                        9000 => 24.0,
                        _ => 48.0,
                    };
                    item = item.class(move |d| d.height(height).padding_y(0.0));
                }
                slots.push(item.finish());
            }
        }

        Scenario::measuring(
            move || {
                let selected = Bind::default_value(Some(format!("v{row}")));
                div()
                    .padding_top(top)
                    .padding_left(60.0)
                    .child(
                        select(selected, move |cx| {
                            vec![
                                cx.value("Choose"),
                                cx.content_layout(move |c, slots| {
                                    if grouped {
                                        slots.push(c.group("Options", |c, slots| options(c, slots, mixed)));
                                    } else {
                                        options(c, slots, mixed);
                                    }
                                })
                                .position(SelectPosition::ItemAligned)
                                .when_some(icon_size, |content, size| content.icon_size(size))
                                .finish(),
                            ]
                        })
                        .open(open)
                        .width(180.0),
                    )
                    .into_element()
            },
            480,
            360,
            scale,
        )
        .expect("select")
    }
}
