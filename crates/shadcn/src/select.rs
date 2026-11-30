//! Select (`ui/select`): a trigger showing the chosen value, opening a list
//! of items below it (`position="popper"`, shadcn's default) or over it with
//! the chosen item on the value (`item-aligned`). The list is as tall as the
//! window lets it be; past that it scrolls, with a chevron at each end that
//! scrolls it while the pointer rests on it. It behaves as a menu: the
//! pointer and the arrow keys highlight, Enter picks, typing jumps, Escape
//! and a click outside close, and closing gives focus back to the trigger.
//!
//! [`select`] is reka's `SelectRoot` and its `SelectTrigger` in one box,
//! since the list floats against the trigger. It keeps what is chosen (its
//! [`Bind`]: a model, a value the caller keeps, or a default; one value
//! with `Option<String>`, several with `Vec<String>`), and its body makes
//! the trigger's value and the list, once (ADR-0026, the slice's select):
//! the list is one held layer that sleeps while closed (ADR-0037, A1), so
//! opening and closing it mounts nothing.
//!
//! ```ignore
//! select(fruit, |cx| {
//!     [
//!         cx.value("Select a fruit").into_element(),
//!         cx.content(|c| [c.item("apple", "Apple")]).into_element(),
//!     ]
//! })
//! .width(180.0)
//! ```

use std::rc::Rc;

use gui::Color;
use gui::Properties;
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Div, Element, ElementKey, FocusHandle, Icon, Slot, Style, div, icon, key_of, text_bound};

use crate::checkbox::Class;
use primitives::Availability;
use primitives::listbox::{Bound, Choice};
use primitives::select::Select;

use crate::design::use_design;
use crate::dropdown_menu::{MenuItem, menu_row};

use crate::focus::StateLook;
use crate::theme::{ColorRole, Tone, use_theme};

/// What a select or a combobox holds: one value (`Option<String>`), or
/// several (`Vec<String>`, reka's `multiple`); the default is none. The
/// devtools show it as `{:?}` prints it.
pub trait SelectModel: Choice<String> + std::fmt::Debug {}

impl<M: Choice<String> + std::fmt::Debug> SelectModel for M {}

/// Where the list opens (`<SelectContent position>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectPosition {
    /// Below the trigger, at least as wide, on the side with room.
    #[default]
    Popper,
    /// Over the trigger, the chosen item (else the first) on the value.
    ItemAligned,
}

/// The key of the trigger's value, which an item-aligned list lines its item up on.
fn value_key() -> ElementKey {
    key_of("select-value")
}

/// The key of the text of the item choosing `value`, which an item-aligned
/// list lines up on the value: each item's own, so the anchor follows a
/// binding and no key moves (ADR-0037, A2).
fn aligned_key(value: &str) -> ElementKey {
    key_of(&format!("select-aligned-item/{value}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectSize {
    #[default]
    Default,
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
    body: Rc<dyn Fn(SelectCx<M>) -> Vec<Element>>,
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
pub struct SelectCx<M: SelectModel> {
    select: Select<String, M>,
}

impl<M: SelectModel> Clone for SelectCx<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: SelectModel> Copy for SelectCx<M> {}

/// The select choosing by `value` (its form fixed here), its trigger's
/// value and its list made by `body`, once, in the select's own scope: a
/// box showing what `body` gives ([`SelectCx::value`], usually) and a
/// chevron, muted while nothing is chosen. A press, Enter, Space or an
/// arrow key opens its [`SelectCx::content`]; typing a letter while closed
/// chooses the item it reaches. Style it as the trigger.
pub fn select<M, I, E>(value: impl Into<Bind<M>>, body: impl Fn(SelectCx<M>) -> I + 'static) -> SelectRoot<M>
where
    M: SelectModel,
    I: IntoIterator<Item = E>,
    E: IntoElement,
{
    let th = use_theme();
    let design = use_design();
    let i = Interaction::new();
    let trigger = div()
        .named("select-trigger")
        .interaction(i)
        .transition(Properties::COLOR | Properties::SHADOW)
        .border_color(move || {
            if i.focus_visible() {
                th.color(ColorRole::Ring)
            } else {
                th.color(ColorRole::Input)
            }
        })
        .ring(move || {
            i.focus_visible()
                .then(|| Ring::new(3.0, th.color(ColorRole::Ring).opacity(0.5)))
        })
        .background(move || {
            let t = th.colors();
            t.dark.then(|| t.input.opacity(if i.hovered() { 0.5 } else { 0.3 }))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(8.0)
        .radius(8.0)
        .border(1.0)
        .padding_left(move || design.select().trigger_start(design.field().padding[0]))
        .padding_right(move || design.select().trigger_end)
        .padding_y(8.0)
        .text_size(14.0)
        .line_height(20.0)
        .nowrap(true)
        .shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.opacity(0.05),
        })
        .cursor_disabled(i)
        .dim_disabled(i, 0.5)
        .height(36.0);
    SelectRoot {
        trigger,
        value: value.into(),
        open: Bind::default(),
        disabled: Value::Fixed(false),
        required: Value::Fixed(false),
        body: Rc::new(move |cx| body(cx).into_iter().map(IntoElement::into_element).collect()),
    }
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
        match size {
            SelectSize::Default => self.height(36.0),
            SelectSize::Sm => self.height(32.0),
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
    fn invalid(self, invalid: bool) -> Self {
        self.invalid(invalid)
    }
}

impl<M: SelectModel> SelectRoot<M> {
    pub fn invalid<K>(mut self, invalid: impl IntoValue<bool, K>) -> Self {
        let invalid = invalid.into_value();
        let th = use_theme();
        self.trigger = self.trigger.with_interaction(move |d, i| {
            let border = invalid.clone();
            let aria = invalid.clone();
            d.aria_invalid(move || flag(&aria))
                .border_color(move || {
                    let t = th.colors();
                    if flag(&border) {
                        t.destructive
                    } else if i.focus_visible() {
                        t.ring
                    } else {
                        t.input
                    }
                })
                .ring(move || {
                    i.focus_visible().then(|| {
                        let t = th.colors();
                        Ring::new(
                            3.0,
                            if flag(&invalid) {
                                t.destructive.opacity(if t.dark { 0.4 } else { 0.2 })
                            } else {
                                t.ring.opacity(0.5)
                            },
                        )
                    })
                })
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
                .children(body(SelectCx { select }))
                .child(
                    icon(Icon::ChevronDown)
                        .opacity(0.5)
                        .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground))),
                );
            select.trigger_bound(root)
        })
        .named("select")
        .into_element()
    }
}

impl<M: SelectModel> SelectCx<M> {
    /// The select's primitive, for a look of its own.
    #[must_use]
    pub fn primitive(self) -> Select<String, M> {
        self.select
    }

    /// `<SelectValue placeholder>`: the chosen items' labels, joined by
    /// `, `, or `placeholder`.
    pub fn value(self, placeholder: impl Into<String>) -> gui::Text {
        let placeholder = placeholder.into();
        let s = self.select;
        text_bound(move || s.shown().unwrap_or_else(|| placeholder.clone()))
            .named("select-value")
            .key(value_key())
            .truncate(true)
            .nowrap(true)
            .overflow_x(Overflow::Hidden)
            .min_width(0.0)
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
    pub fn content<I, E>(self, items: impl FnOnce(ContentCx<M>) -> I + 'static) -> SelectContent<M>
    where
        I: IntoIterator<Item = E>,
        E: IntoElement,
    {
        let th = use_theme();
        let root = div()
            .named("select-content")
            .background(th.bind_ink(Tone::role(ColorRole::Popover)))
            .text_color(th.bind_ink(Tone::role(ColorRole::PopoverForeground)))
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_width(128.0)
            .overflow(Overflow::Hidden)
            .radius(8.0)
            .border(1.0)
            .border_color(th.bind_ink(Tone::role(ColorRole::Border)))
            .shadow([
                Shadow {
                    x: 0.0,
                    y: 4.0,
                    blur: 6.0,
                    spread: -1.0,
                    color: Color::BLACK.opacity(0.1),
                },
                Shadow {
                    x: 0.0,
                    y: 2.0,
                    blur: 4.0,
                    spread: -2.0,
                    color: Color::BLACK.opacity(0.1),
                },
            ]);
        SelectContent {
            select: self.select,
            root,
            position: SelectPosition::default(),
            items: Box::new(move |c| items(c).into_iter().map(IntoElement::into_element).collect()),
        }
    }
}

/// A list being built ([`SelectCx::content`]); it is an element.
#[must_use]
pub struct SelectContent<M: SelectModel> {
    select: Select<String, M>,
    root: Div,
    position: SelectPosition,
    items: Box<dyn FnOnce(ContentCx<M>) -> Vec<Element>>,
}

impl<M: SelectModel> SelectContent<M> {
    /// Where the list opens (`position="…"`; below the trigger by default).
    pub fn position(mut self, position: SelectPosition) -> Self {
        self.position = position;
        self
    }
}

impl<M: SelectModel> Fluent for SelectContent<M> {}

impl<M: SelectModel> Styled for SelectContent<M> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<M: SelectModel> IntoElement for SelectContent<M> {
    fn into_element(self) -> Element {
        let Self {
            select: s,
            root,
            position,
            items,
        } = self;
        let aligned = position == SelectPosition::ItemAligned;
        let items = items(ContentCx {
            select: s,
            position,
            group: None,
        });
        // The root's column stretches the viewport across it (`w-full`): a
        // percentage would resolve before the root's min width applies.
        let viewport = s.viewport(
            div()
                .named("select-viewport")
                .min_height(0.0)
                .overflow_y(Overflow::Scroll)
                .overflow_x(Overflow::Hidden)
                .scrollbar_hidden(true)
                .padding(4.0)
                .children(items),
            aligned,
        );
        let button = move |up: bool| {
            show(
                move || s.is_open() && if up { s.can_scroll().0 } else { s.can_scroll().1 },
                move || scroll_button(s, if up { Icon::ChevronUp } else { Icon::ChevronDown }, up),
            )
        };
        let root = root.child(button(true)).child(viewport).child(button(false));
        let popper = primitives::select::POPPER.side_offset(4.0).positioning();
        s.content_bound(
            root,
            s.positioning(aligned, popper, value_key(), |v: &String| aligned_key(v)),
        )
        .into_element()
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
pub struct ContentCx<M: SelectModel> {
    select: Select<String, M>,
    position: SelectPosition,
    /// The label node of the group these parts are in.
    group: Option<gui::NodeRef>,
}

impl<M: SelectModel> Clone for ContentCx<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: SelectModel> Copy for ContentCx<M> {}

impl<M: SelectModel> ContentCx<M> {
    /// A group of items (`<SelectGroup>`) that `items` makes, named to
    /// assistive technology by the [`Self::label`] inside it.
    pub fn group<I, E>(self, items: impl FnOnce(Self) -> I) -> Div
    where
        I: IntoIterator<Item = E>,
        E: IntoElement,
    {
        let label = gui::NodeRef::new();
        let inner = Self {
            group: Some(label),
            ..self
        };
        primitives::select::group(div().named("select-group"), label).children(items(inner))
    }

    /// A label (`<SelectLabel>`): `text-muted-foreground px-2 py-1.5
    /// text-xs`; inside a [`Self::group`] it names the group.
    pub fn label(self, label: &str) -> Div {
        let th = use_theme();
        let d = div()
            .named("select-label")
            .text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground)))
            .padding_x(8.0)
            .padding_y(6.0)
            .text_size(12.0)
            .line_height(16.0)
            .child(label.to_owned());
        match self.group {
            Some(group) => primitives::select::group_label(d, group),
            None => d,
        }
    }

    /// `bg-border pointer-events-none -mx-1 my-1 h-px`.
    pub fn separator(self) -> Div {
        let th = use_theme();
        primitives::select::separator(
            div()
                .background(th.bind_ink(Tone::role(ColorRole::Border)))
                .margin_x(-4.0)
                .margin_y(4.0)
                .height(1.0)
                .named("select-separator"),
        )
    }

    /// An item choosing `value`, showing `label` (add more of its text with
    /// `.child`); a chosen one carries a check on the right (`absolute
    /// right-2 size-3.5`, muted as the `[&_svg]` rule makes it).
    pub fn item(self, value: impl Into<String>, label: impl Into<String>) -> SelectItem<M> {
        SelectItem {
            cx: self,
            value: value.into(),
            label: label.into(),
            disabled: Value::Fixed(false),
            children: Vec::new(),
            class: None,
        }
    }
}

/// An item being built ([`ContentCx::item`]); it is an element.
#[must_use]
pub struct SelectItem<M: SelectModel> {
    cx: ContentCx<M>,
    value: String,
    label: String,
    disabled: Value<bool>,
    children: Vec<Element>,
    class: Option<Class>,
}

impl<M: SelectModel> SelectItem<M> {
    /// Not usable: a value, or a closure read by the item's bindings.
    pub fn disabled<K>(mut self, disabled: impl IntoValue<bool, K>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Classes after the item's own, its highlight's included.
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(Slot(Rc::new(f)));
        self
    }
}

impl<M: SelectModel> IntoElement for SelectItem<M> {
    fn into_element(self) -> Element {
        let Self {
            cx,
            value,
            label,
            disabled,
            children,
            class,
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
            .background(move || lit().then(|| th.color(ColorRole::Accent)))
            .text_color(move || color_lit().then(|| th.color(ColorRole::AccentForeground)));
        if let Value::Bound(f) = &disabled {
            let f = Rc::clone(f);
            d = d.opacity(move || if f() { 0.5 } else { 1.0 });
        }
        let chosen = value.clone();
        let item_text = gui::text(label.clone()).named("select-item-text");
        let item_text = if cx.position == SelectPosition::ItemAligned {
            item_text.key(aligned_key(&value))
        } else {
            item_text
        };
        let d = d
            .named("select-item")
            .width(pct(100.0))
            .padding_left(8.0)
            .padding_right(32.0)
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
            Some(f) => (f.0)(d),
            None => d,
        };
        let availability = move || {
            Availability::from_disabled(match &disabled {
                Value::Fixed(d) => *d,
                Value::Bound(f) => f(),
            })
        };
        s.item_bound(
            d,
            value,
            Rc::<str>::from(label.as_str()),
            FocusHandle::new(),
            availability,
        )
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use gui::{Scenario, Signal, component, on_unmounted, text};

    gui::engine_local! {
        /// The probes set up and unmounted so far.
        [Fork] static PROBES: Cell<(u32, u32)> = Cell::new((0, 0));
    }

    /// A component counting its setups and unmounts.
    fn probe() -> Element {
        component((), |_| {
            PROBES.set((PROBES.get().0.saturating_add(1), PROBES.get().1));
            on_unmounted(|| PROBES.set((PROBES.get().0, PROBES.get().1.saturating_add(1))));
            || text("probe").into_element()
        })
        .into_element()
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
                            [
                                cx.value("Pick").into_element(),
                                cx.content(|c| ["a", "b", "c"].map(|v| c.item(v, v.to_uppercase()).child(probe())))
                                    .into_element(),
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
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        select(Bind::<Option<String>>::default(), |cx| {
                            [
                                cx.value("Pick").into_element(),
                                cx.content(|c| {
                                    [
                                        c.group(|g| {
                                            [
                                                g.label("Fruits").into_element(),
                                                g.item("apple", "Apple").into_element(),
                                            ]
                                        }),
                                        c.separator(),
                                        c.group(|g| [g.item("leek", "Leek")]),
                                    ]
                                })
                                .into_element(),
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
        s.settle().expect("settled");
        let mut ts = gui::text::TextSystem::new();
        let tree = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "w", &mut ts);
        let nodes: std::collections::HashMap<_, _> = tree.nodes.iter().cloned().collect();
        let groups: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == gui::Role::Group)
            .collect();
        assert_eq!(groups.len(), 2, "both groups are told");
        let text_of = |id: &accesskit::NodeId| {
            nodes.get(id).and_then(|n| {
                n.label().map(str::to_owned).or_else(|| {
                    n.children().iter().find_map(|c| {
                        nodes
                            .get(c)
                            .and_then(|k| k.label().or_else(|| k.value()).map(str::to_owned))
                    })
                })
            })
        };
        let names: Vec<Vec<Option<String>>> = groups
            .iter()
            .map(|(_, g)| g.labelled_by().iter().map(text_of).collect())
            .collect();
        assert_eq!(
            names,
            [vec![Some("Fruits".to_owned())], vec![]],
            "the labelled group is named by its label; the other is unnamed"
        );
        assert!(
            !tree.nodes.iter().any(|(_, n)| n.role() == gui::Role::Splitter),
            "the separator is hidden from assistive technology"
        );
    }
}
