//! Dropdown menu (`ui/dropdown-menu`), and the menu parts every menu shares.
//!
//! The behaviour is `primitives`' (ADR-0025, group 4): the menu engine
//! ([`primitives::menu::Menu`]) and the dropdown's trigger
//! ([`primitives::dropdown_menu::DropdownMenu`]). This file draws them:
//! each part makes its look once and hands it to the primitive's part
//! function, which adds the behaviour. The parts nest as in Vue:
//! [`dropdown_menu`](fn@crate::dropdown_menu) keeps whether it is open, its own (`default_open`) or
//! the caller's (`open`, `v-model:open`), and is the anchor its
//! [`dropdown_menu_content`] opens against; the [`dropdown_menu_trigger`]
//! and the items below read it. A [`dropdown_menu_sub`] is a level of its
//! own, holding its sub trigger and sub content.
//!
//! ```ignore
//! dropdown_menu()
//!     .child(dropdown_menu_trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Open")))
//!     .child(dropdown_menu_content().align(SideAlign::Start).width(224.0)
//!         .child(dropdown_menu_item("Profile", MenuItem::default()).on_select(|_| ()).child("Profile")))
//! ```
//!
//! The highlight is focus: a row is lit while its node holds focus
//! ([`gui::Interaction::focused`]), so moving it renders no row. A sub
//! trigger is lit while focused or while its submenu is open (`focus:bg-accent
//! data-open:bg-accent`, in all three menus).

use std::rc::Rc;

use gui::prelude::*;
use gui::{
    Bind, Callback, Dismiss, Div, Element, FocusHandle, Icon, Interaction, Model, Positioning, Side, SideAlign, Text,
    div, icon, text,
};

use gui::style::Origin;

use primitives::context_menu::ContextMenu;
use primitives::dropdown_menu::DropdownMenu;
use primitives::menu::{Menu, MenuOptions};
use primitives::{Availability, Item};

use crate::motion::popper;
use crate::theme::{ColorRole, ThemeHandle, Tone, use_theme};

/// What an item looks like and whether it takes input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct MenuItem {
    /// Indented to line up with checkbox and radio items (`inset`).
    pub inset: bool,
    /// Prevent selection and keyboard activation of this item.
    pub disabled: bool,
    /// Choose the row's normal or destructive styling.
    pub variant: MenuItemVariant,
}

impl MenuItem {
    setters!(const
        inset: bool,
        disabled: bool,
        variant: MenuItemVariant,
    );
}

/// Visual emphasis for a selectable menu row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MenuItemVariant {
    /// Use the menu's ordinary text and focus colours.
    #[default]
    Default,
    /// Mark an action as destructive using the theme's destructive colour.
    Destructive,
}

impl MenuItem {
    /// Create a row skipped by keyboard navigation and activation.
    pub const DISABLED: Self = Self {
        inset: false,
        disabled: true,
        variant: MenuItemVariant::Default,
    };
    /// Align the row's label with labels following an icon.
    pub const INSET: Self = Self {
        inset: true,
        disabled: false,
        variant: MenuItemVariant::Default,
    };
    /// Use destructive styling for a selectable action.
    pub const DESTRUCTIVE: Self = Self {
        inset: false,
        disabled: false,
        variant: MenuItemVariant::Destructive,
    };

    fn availability(self) -> Availability {
        Availability::from_disabled(self.disabled)
    }
}

/// The look every menu row shares: `relative flex cursor-default items-center
/// gap-2 rounded-sm px-2 py-1.5 text-sm select-none data-[disabled]:opacity-50
/// data-[inset]:pl-8`, not highlighted; [`menu_lit`] adds the highlight.
pub(crate) fn menu_row_base(t: ThemeHandle, item: MenuItem) -> Div {
    let design = crate::use_design();
    menu_row(item)
        .radius(move || t.corner(design.menu_row_corner()))
        .padding(move || {
            let [x, y] = design.menu_row_padding();
            gui::style::Edges {
                left: x,
                right: x,
                top: y,
                bottom: y,
            }
        })
        .when(item.inset, |d| d.padding_left(32.0))
        .when(item.variant == MenuItemVariant::Destructive, |d| {
            d.text_color(move || t.color(ColorRole::Destructive))
        })
}

pub(crate) fn menu_row(item: MenuItem) -> Div {
    div()
        .position(Position::Relative)
        .display(Display::Flex)
        .cursor(Cursor::Default)
        .align_items(Align::Center)
        .gap(8.0)
        .radius(6.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .text_size(14.0)
        .line_height(20.0)
        .when(item.inset, |d| d.padding_left(32.0))
        .when(item.disabled, |d| d.opacity(0.5))
}

/// A row's highlight bound to `lit` (read where the node resolves, so a
/// highlight moving renders nothing) or to a finger's press, on top of
/// [`menu_row_base`]:
/// `focus:bg-accent focus:text-accent-foreground` (the destructive variant:
/// `text-destructive focus:bg-destructive/10`, `/20` in dark).
pub(crate) fn menu_lit(d: Div, t: ThemeHandle, item: MenuItem, lit: impl Fn() -> bool + 'static) -> Div {
    d.with_interaction(|d, i| menu_lit_by(d, t, item, move || lit() || i.touched()))
}

fn menu_lit_by(d: Div, t: ThemeHandle, item: MenuItem, lit: impl Fn() -> bool + 'static) -> Div {
    crate::base_parts::frame(d, move |style| {
        let highlighted = lit();
        if item.variant == MenuItemVariant::Destructive {
            style.background(highlighted.then(|| {
                t.color(ColorRole::Destructive)
                    .opacity(if t.scheme() == crate::theme::Scheme::Dark {
                        0.2
                    } else {
                        0.1
                    })
            }))
        } else {
            style
                .background(highlighted.then(|| t.color(ColorRole::Accent)))
                .text_color(highlighted.then(|| t.color(ColorRole::AccentForeground)))
        }
    })
}

/// The box a checkbox or radio item's mark sits in:
/// `pointer-events-none absolute left-2 flex size-3.5 items-center justify-center`.
pub(crate) fn menu_indicator(mark: Option<gui::Element>) -> Div {
    div()
        .position(Position::Absolute)
        .left(8.0)
        .display(Display::Flex)
        .size(14.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .pass_through()
        .child(mark)
}

/// The check of a checked checkbox item (`Check class="size-4"`).
pub(crate) fn menu_check() -> gui::Element {
    icon(Icon::Check).into_element()
}

/// The dot of a chosen radio item (`Circle class="size-2 fill-current"`): a
/// filled circle in the row's text colour, which its highlight turns.
fn menu_dot(t: ThemeHandle, row: Interaction) -> gui::Element {
    div()
        .size(8.0)
        .radius(9999.0)
        .background(move || {
            t.color(if row.focused() {
                ColorRole::AccentForeground
            } else {
                ColorRole::PopoverForeground
            })
        })
        .into_element()
}

/// The content's box: `bg-popover text-popover-foreground min-w-[8rem]
/// rounded-md border p-1`, without its shadow and overflow, which differ.
pub(crate) fn menu_box(t: ThemeHandle) -> Div {
    let design = crate::use_design();
    menu_surface(t)
        .min_width(128.0)
        .padding(move || design.menu_panel_padding())
}

/// A flush panel paints its perimeter outside the box so its rows reach the edges.
pub(crate) fn menu_surface(t: ThemeHandle) -> Div {
    let design = crate::use_design();
    let surface = div()
        .background(t.bind_ink(Tone::role(ColorRole::Popover)))
        .text_color(t.bind_ink(Tone::role(ColorRole::PopoverForeground)))
        .border_color(t.bind_ink(Tone::role(ColorRole::Border)));
    crate::base_parts::frame(surface, move |style| {
        let flush = design.flush_menu();
        style
            .radius(t.corner(design.menu_popup_corner()))
            .border(f32::from(!flush))
            .ring(flush.then(|| Ring::new(1.0, t.ink(design.menu_popup_ring()))))
    })
}

/// `bg-border -mx-1 my-1 h-px`.
pub(crate) fn menu_separator(t: ThemeHandle) -> Div {
    let design = crate::use_design();
    div()
        .background(move || t.color(ColorRole::Border))
        .margin_x(-4.0)
        .margin_y(move || design.menu_panel_padding())
        .height(1.0)
}

/// A separator between a menu's items: [`menu_separator`], read as one.
pub(crate) fn menu_item_separator(t: ThemeHandle) -> Div {
    let design = crate::use_design();
    primitives::menu::separator(menu_separator(t).background(move || t.ink(design.menu().separator)))
}

/// A group of items: `role=group`, unnamed (it has no label part to point
/// at; reka points at one that may not exist).
pub(crate) fn menu_group(d: Div) -> Div {
    primitives::menu::group(d, None)
}

/// `text-muted-foreground ml-auto text-xs tracking-widest`.
pub(crate) fn menu_shortcut(t: ThemeHandle, keys: &str) -> Text {
    text(keys)
        .text_color(move || t.color(ColorRole::MutedForeground))
        .margin_left(Length::Auto)
        .text_size(12.0)
        .line_height(16.0)
        .tracking(0.1)
}

// ── The parts every menu builds on (dropdown, context menu, menubar) ──

/// What a menu root is given: whether it is open, and whether it is modal.
#[derive(Clone)]
pub struct ScopedMenu<F> {
    root: Div,
    props: MenuRootProps,
    scope: fn(MenuRootProps) -> F,
    parts: Vec<MenuSlot<F>>,
}

impl<F> ScopedMenu<F> {
    pub(crate) fn new(root: Div, scope: fn(MenuRootProps) -> F) -> Self {
        Self {
            root,
            props: MenuRootProps::default(),
            scope,
            parts: Vec::new(),
        }
    }

    /// Attach a trigger or panel belonging to this menu family.
    pub fn child(mut self, part: impl Into<MenuSlot<F>>) -> Self {
        self.parts.push(part.into());
        self
    }

    /// Share the open state with a caller-owned model.
    pub fn open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.props.open = self.props.open.with_model(model);
        self
    }

    /// Choose whether interaction outside the open panel is blocked.
    pub fn modal(mut self, modal: bool) -> Self {
        self.props.modal = modal;
        self
    }

    /// Set the initial open state of an uncontrolled menu.
    pub fn default_open(mut self, open: bool) -> Self {
        self.props.open = self.props.open.with_default(open);
        self
    }

    /// Observe requested changes to the menu's open state.
    pub fn on_open_change(mut self, change: impl Into<Callback<bool>>) -> Self {
        self.props.open = self.props.open.on_change(change);
        self
    }
}

impl ScopedMenu<ContextMenu> {
    /// Set how long a held press waits before opening this menu.
    pub fn press_open_delay(mut self, delay: std::time::Duration) -> Self {
        self.props.press_open_delay = Some(delay);
        self
    }
}

impl<F: Copy + 'static> IntoElement for ScopedMenu<F> {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let scope = (self.scope)(self.props);
            self.root.children(self.parts.into_iter().map(|part| part.build(scope)))
        })
        .into_element()
    }
}

/// Supplies the behaviour and type family for a menu panel's rows.
pub trait MenuScope {
    /// Identifies the menu family accepted by this scope's children.
    type Family;
}
impl MenuScope for DropdownMenu {
    type Family = Self;
}
impl MenuScope for ContextMenu {
    type Family = Self;
}
impl MenuScope for primitives::menubar::MenubarMenu {
    type Family = Self;
}

/// Builds a row with the menu instance that owns its interactions.
#[derive(Clone)]
pub struct RowBody(Rc<dyn Fn(Menu) -> Element>);
impl RowBody {
    fn new(build: impl Fn(Menu) -> Element + 'static) -> Self {
        Self(Rc::new(build))
    }
    fn build(&self, menu: Menu) -> Element {
        (self.0)(menu)
    }
}

/// A child that the panel can construct for a level of its menu family.
pub trait RowOf<F> {
    /// Convert a typed row into content built inside its owning menu.
    fn into_row(self) -> RowBody;
}

impl<F, E: IntoElement> RowOf<F> for E {
    fn into_row(self) -> RowBody {
        let node = self.into_element();
        RowBody::new(move |_| node.clone())
    }
}

/// A trigger or panel description consumed by its menu root.
#[derive(Clone)]
pub enum MenuSlot<F> {
    /// Installs the control that opens this menu.
    Trigger(MenuTrigger<F>),
    /// Installs the floating panel that receives this menu's rows.
    Panel(Box<MenuPanel<F>>),
}

impl<F: Copy + 'static> MenuSlot<F> {
    pub(crate) fn build(self, scope: F) -> Element {
        match self {
            Self::Trigger(trigger) => (trigger.0)(scope),
            Self::Panel(panel) => panel.build(scope),
        }
    }
}

impl<F> From<MenuPanel<F>> for MenuSlot<F> {
    fn from(panel: MenuPanel<F>) -> Self {
        Self::Panel(Box::new(panel))
    }
}

/// The caller's trigger box decorated by its own scope.
#[derive(Clone)]
pub struct MenuTrigger<F>(Rc<dyn Fn(F) -> Element>);
impl<F: 'static> MenuTrigger<F> {
    pub(crate) fn new(node: Div, decorate: impl Fn(F, Div) -> Div + 'static) -> Self {
        Self(Rc::new(move |scope| decorate(scope, node.clone()).into_element()))
    }

    /// Place the decorated trigger inside a layout while keeping the menu anchored to its control.
    pub fn wrap<E: IntoElement>(self, layout: impl Fn(Element) -> E + 'static) -> Self {
        Self(Rc::new(move |scope| layout((self.0)(scope)).into_element()))
    }
}
impl<F> From<MenuTrigger<F>> for MenuSlot<F> {
    fn from(trigger: MenuTrigger<F>) -> Self {
        Self::Trigger(trigger)
    }
}

/// Floating panel with rows built on opening.
#[derive(Clone)]
pub struct MenuPanel<F> {
    node: Div,
    rows: Vec<RowBody>,
    menu: fn(F) -> Menu,
    place: MenuPlace<F>,
}

impl<F: Copy + 'static> MenuPanel<F> {
    pub(crate) fn new(node: Div, place: MenuPlace<F>, menu: fn(F) -> Menu) -> Self {
        Self {
            node,
            place,
            rows: Vec::new(),
            menu,
        }
    }

    pub(crate) fn build(self, scope: F) -> Element {
        mounted_panel((self.menu)(scope), self.node, self.rows, move || {
            self.place.positioning(scope)
        })
    }

    /// Append one row from the panel's menu family.
    pub fn child(mut self, child: impl RowOf<F::Family>) -> Self
    where
        F: MenuScope,
    {
        self.rows.push(child.into_row());
        self
    }

    /// Append rows in the order used for display and keyboard navigation.
    pub fn children<E: RowOf<F::Family>>(mut self, children: impl IntoIterator<Item = E>) -> Self
    where
        F: MenuScope,
    {
        self.rows.extend(children.into_iter().map(RowOf::into_row));
        self
    }

    /// Align the popup along the chosen side of its anchor.
    pub fn align(mut self, align: SideAlign) -> Self {
        if let MenuPlace::Anchored { align: value, .. } = &mut self.place {
            *value = align;
        }
        self
    }

    /// Choose the preferred side of the anchor for the popup.
    pub fn side(mut self, side: Side) -> Self {
        if let MenuPlace::Anchored { side: value, .. } = &mut self.place {
            *value = side;
        }
        self
    }
}

impl<F> Fluent for MenuPanel<F> {}
impl<F> Styled for MenuPanel<F> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.node.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<Interaction> {
        self.node.node_interaction()
    }
}

pub(crate) fn mounted_panel(
    menu: Menu,
    node: Div,
    rows: Vec<RowBody>,
    position: impl Fn() -> Positioning + Copy + 'static,
) -> Element {
    gui::component::show(
        move || menu.is_open(),
        move || {
            gui::deferred_at(
                position,
                menu.open_content(node.clone().children(rows.iter().map(|row| row.build(menu)))),
            )
            .placement(menu.placed())
        },
    )
    .into_element()
}

impl<F> MenuPlace<F> {
    pub(crate) fn positioning(self, scope: F) -> Positioning {
        match self {
            Self::Anchored {
                side,
                align,
                offset,
                fit_height,
            } => Positioning::Anchored {
                side,
                align,
                offset,
                fit_height,
                match_width: false,
            },
            Self::Tracked(position) => position(scope),
        }
    }
}

/// Options supplied when creating a menu root.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MenuRootProps {
    /// Binding for the open state.
    pub open: Bind<bool>,
    /// Modality policy for the open panel.
    pub modal: bool,
    /// A context menu's long press (reka's `pressOpenDelay`); none: the
    /// engine's 700 ms.
    pub press_open_delay: Option<std::time::Duration>,
}

impl MenuRootProps {
    setters!(
        open: Bind<bool>,
        modal: bool,
        press_open_delay: Option<std::time::Duration>,
    );
}

impl Default for MenuRootProps {
    fn default() -> Self {
        Self {
            open: Bind::default(),
            modal: MenuOptions::DEFAULT.modal,
            press_open_delay: None,
        }
    }
}

impl MenuRootProps {
    /// The open bind, for a root's `use_model`.
    pub(crate) fn open_bind(&self) -> &Bind<bool> {
        &self.open
    }

    /// The menu's options, as the root is made.
    pub(crate) fn options(&self) -> MenuOptions {
        MenuOptions::DEFAULT.modal(self.modal)
    }
}

/// Where a menu's content opens.
#[derive(Clone, Copy)]
pub(crate) enum MenuPlace<F> {
    /// Against the root (the anchor), on `side`, lined up by `align`.
    Anchored {
        side: Side,
        align: SideAlign,
        offset: f32,
        fit_height: bool,
    },
    /// Resolve the pointer or submenu side in the mounted scope.
    Tracked(fn(F) -> Positioning),
}

/// A pick of a menu item (reka's `select` event), handed to its
/// `on_select`: the menu closes after it unless the handler keeps it open
/// ([`Self::keep_open`], reka's `event.preventDefault()`).
///
/// Made by the pick, in the world that picks: a check's pick keeps its own.
#[derive(Clone, Debug, Default)]
pub struct SelectEvent {
    keep: Rc<gui::engine::WorldCell<bool>>,
}

impl SelectEvent {
    /// Leave the menu open after this pick.
    pub fn keep_open(&self) {
        self.keep.set(true);
    }

    /// Whether a handler kept the menu open.
    #[must_use]
    pub fn kept_open(&self) -> bool {
        self.keep.get()
    }

    /// Hand a pick to `on_select`; what the menu does then.
    fn pick(on_select: Option<&Callback<Self>>) -> Dismiss {
        let event = Self::default();
        if let Some(callback) = on_select {
            callback.call(event.clone());
        }
        if event.kept_open() {
            Dismiss::Veto
        } else {
            Dismiss::Close
        }
    }
}

/// A selectable row with ordinary icon, text and shortcut children.
#[derive(Clone)]
pub struct MenuEntry<F, V> {
    node: Div,
    label: Rc<str>,
    item: MenuItem,
    on_select: Option<Callback<SelectEvent>>,
    value: V,
    family: std::marker::PhantomData<F>,
}

impl<V> MenuEntry<DropdownMenu, V> {
    /// Adds an Item in the dropdown content slot. Its XS size has no default
    /// inset here. The caller can still set padding on the Item parts.
    /// Passing a constructed Item to [`Self::child`] keeps its standalone geometry.
    pub fn item(
        self,
        variant: crate::ItemVariant,
        size: crate::ItemSize,
        parts: impl for<'s> FnOnce(
            crate::base_parts::Parts<'s, crate::item::ItemScope>,
        ) -> crate::base_parts::Parts<'s, crate::item::ItemScope>,
    ) -> Self {
        self.child(crate::item::item_at(
            variant,
            size,
            crate::item::ItemPlacement::Dropdown,
            parts,
        ))
    }
}

impl<F, V> MenuEntry<F, V> {
    /// Append visible content to this selectable row.
    pub fn child(mut self, node: impl IntoElement) -> Self {
        self.node = self.node.child(node);
        self
    }
    /// Handle activation and optionally keep the enclosing menu open.
    pub fn on_select(mut self, f: impl Into<Callback<SelectEvent>>) -> Self {
        self.on_select = Some(f.into());
        self
    }
    fn new(node: Div, label: &str, item: MenuItem, value: V) -> Self {
        Self {
            node,
            label: label.into(),
            item,
            on_select: None,
            value,
            family: Default::default(),
        }
    }
    fn row(&self, menu: Menu) -> (Div, Item<()>) {
        let focus = FocusHandle::new();
        let root = menu_lit(self.node.clone(), use_theme(), self.item, move || {
            menu.is_highlighted(focus)
        });
        (
            root,
            Item::new((), focus)
                .label(self.label.clone())
                .availability(self.item.availability()),
        )
    }
}

impl<F, V> Fluent for MenuEntry<F, V> {}
impl<F, V> Styled for MenuEntry<F, V> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.node.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<Interaction> {
        self.node.node_interaction()
    }
}

impl<F: 'static> RowOf<F> for MenuEntry<F, ()> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |menu| {
            let (root, item) = self.row(menu);
            let pick = self.on_select.clone();
            menu.item(root, item, move |()| SelectEvent::pick(pick.as_ref()))
                .into_element()
        })
    }
}
impl<F> MenuEntry<F, Bind<bool>> {
    /// Bind checked state in both directions to the caller's model.
    pub fn model(mut self, value: impl Into<Model<bool>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }
    /// Read the caller's checked value whenever the item is displayed or activated.
    pub fn checked<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }
    /// Set the initial state for an uncontrolled checkbox row.
    pub fn default_checked(mut self, value: bool) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Receive the requested checked state on activation.
    pub fn on_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}
impl<F: 'static> RowOf<F> for MenuEntry<F, Bind<bool>> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |menu| {
            let (root, item) = self.row(menu);
            let checked = gui::component::once::use_model(self.value.clone());
            let pick = self.on_select.clone();
            let state = move || checked.get() == Some(true);
            let root = root.child(menu_indicator(Some(
                gui::component::show(state, menu_check).into_element(),
            )));
            menu.checkbox_item(
                root,
                item,
                move || state().into(),
                move |next| {
                    checked.set(next);
                    SelectEvent::pick(pick.as_ref())
                },
            )
            .into_element()
        })
    }
}

/// Builds a radio choice with the menu and selection shared by its group.
#[derive(Clone)]
pub struct ChoiceBody(Rc<dyn Fn(Menu, gui::component::once::UseModel<String>) -> Element>);
impl ChoiceBody {
    fn new(build: impl Fn(Menu, gui::component::once::UseModel<String>) -> Element + 'static) -> Self {
        Self(Rc::new(build))
    }
    fn build(&self, menu: Menu, model: gui::component::once::UseModel<String>) -> Element {
        (self.0)(menu, model)
    }
}
/// A radio item accepted by a choice group of this menu family.
pub trait ChoiceOf<F> {
    /// Build the choice in the context of the enclosing selection group.
    fn into_choice(self) -> ChoiceBody;
}
impl<F, E: IntoElement> ChoiceOf<F> for E {
    fn into_choice(self) -> ChoiceBody {
        let node = self.into_element();
        ChoiceBody::new(move |_, _| node.clone())
    }
}
impl<F: 'static> ChoiceOf<F> for MenuEntry<F, String> {
    fn into_choice(self) -> ChoiceBody {
        ChoiceBody::new(move |menu, model| {
            let (root, item) = self.row(menu);
            let value = self.value.clone();
            let chosen = move || model.with(|s| s == &value) == Some(true);
            let mark = chosen.clone();
            let t = use_theme();
            let root = root.with_interaction(|node, i| {
                node.child(menu_indicator(Some(
                    gui::component::show(mark, move || menu_dot(t, i)).into_element(),
                )))
            });
            let value = self.value.clone();
            let pick = self.on_select.clone();
            menu.radio_item(root, item, chosen, move |()| {
                model.set(value.clone());
                SelectEvent::pick(pick.as_ref())
            })
            .into_element()
        })
    }
}

/// A group of related rows sharing the enclosing menu's navigation.
#[derive(Clone)]
pub struct MenuGroup<F> {
    node: Div,
    rows: Vec<RowBody>,
    family: std::marker::PhantomData<F>,
}
impl<F> MenuGroup<F> {
    pub(crate) fn new(node: Div) -> Self {
        Self {
            node: menu_group(node),
            rows: Vec::new(),
            family: Default::default(),
        }
    }
    /// Append a row belonging to this group's menu family.
    pub fn child(mut self, row: impl RowOf<F>) -> Self {
        self.rows.push(row.into_row());
        self
    }
    /// Append related rows in display order.
    pub fn children<E: RowOf<F>>(mut self, rows: impl IntoIterator<Item = E>) -> Self {
        self.rows.extend(rows.into_iter().map(RowOf::into_row));
        self
    }
}
impl<F: 'static> RowOf<F> for MenuGroup<F> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |menu| {
            self.node
                .clone()
                .children(self.rows.iter().map(|row| row.build(menu)))
                .into_element()
        })
    }
}

/// A row the menu has only when `when` holds as it opens: an item that applies
/// to what the menu was opened on (a context menu's target), absent from the
/// panel and its keyboard navigation otherwise. Read as the panel mounts, so
/// it holds for as long as the menu stays open.
pub fn menu_row_if<F, R: RowOf<F>>(when: impl Fn() -> bool + 'static, row: R) -> MenuRowIf<F> {
    MenuRowIf {
        when: Rc::new(when),
        row: row.into_row(),
        family: Default::default(),
    }
}

/// A row present only while its condition held at opening ([`menu_row_if`]).
#[derive(Clone)]
pub struct MenuRowIf<F> {
    when: Rc<dyn Fn() -> bool>,
    row: RowBody,
    family: std::marker::PhantomData<F>,
}
impl<F: 'static> RowOf<F> for MenuRowIf<F> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |menu| {
            if gui::untracked(|| (self.when)()) {
                self.row.build(menu)
            } else {
                gui::div().into_element()
            }
        })
    }
}

/// A group of radio choices sharing one selected string value.
#[derive(Clone)]
pub struct MenuChoices<F> {
    node: Div,
    value: Bind<String>,
    rows: Vec<ChoiceBody>,
    family: std::marker::PhantomData<F>,
}
impl<F> MenuChoices<F> {
    pub(crate) fn new(node: Div) -> Self {
        Self {
            node: menu_group(node),
            value: Bind::default(),
            rows: Vec::new(),
            family: Default::default(),
        }
    }
    /// Append a radio item of the same menu family.
    pub fn child(mut self, row: impl ChoiceOf<F>) -> Self {
        self.rows.push(row.into_choice());
        self
    }
    /// Append radio choices in display order.
    pub fn children<E: ChoiceOf<F>>(mut self, rows: impl IntoIterator<Item = E>) -> Self {
        self.rows.extend(rows.into_iter().map(ChoiceOf::into_choice));
        self
    }
    /// Bind the selected value in both directions to the caller's model.
    pub fn model(mut self, value: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }
    /// Set the initial value of an uncontrolled radio group.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }
    /// Receive the value requested by a radio choice.
    pub fn on_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}
impl<F: 'static> RowOf<F> for MenuChoices<F> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |menu| {
            let value = gui::component::once::use_model(self.value.clone());
            self.node
                .clone()
                .children(self.rows.iter().map(|row| row.build(menu, value)))
                .into_element()
        })
    }
}

/// Scope for rows that operate on a submenu of this family.
#[derive(Clone, Copy)]
pub struct SubScope<F>(Menu, std::marker::PhantomData<F>);
impl<F> MenuScope for SubScope<F> {
    type Family = F;
}
/// Holds the trigger and panel for a nested menu.
#[derive(Clone)]
pub struct Submenu<F> {
    node: Div,
    open: Bind<bool>,
    parts: Vec<MenuSlot<SubScope<F>>>,
}
impl<F> Submenu<F> {
    pub(crate) fn new(node: Div) -> Self {
        Self {
            node,
            open: Bind::default(),
            parts: Vec::new(),
        }
    }
    /// Attach a trigger or panel that belongs to this submenu.
    pub fn child(mut self, part: impl Into<MenuSlot<SubScope<F>>>) -> Self {
        self.parts.push(part.into());
        self
    }
    /// Bind the submenu's open state to a caller-owned model.
    pub fn open(mut self, value: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(value);
        self
    }
    /// Choose whether an uncontrolled submenu starts open.
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = self.open.with_default(value);
        self
    }
    /// Receive requests to open or close this submenu.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}
impl<F: Copy + 'static> RowOf<F> for Submenu<F> {
    fn into_row(self) -> RowBody {
        RowBody::new(move |parent| {
            let sub = SubScope(
                parent.submenu(gui::component::once::use_model(self.open.clone())),
                Default::default(),
            );
            self.node
                .clone()
                .children(self.parts.iter().cloned().map(|part| part.build(sub)))
                .into_element()
        })
    }
}

pub(crate) fn menu_item<F>(root: Div, label: &str, item: MenuItem) -> MenuEntry<F, ()> {
    MenuEntry::new(root, label, item, ())
}
pub(crate) fn menu_checkbox_item<F>(root: Div, label: &str, disabled: bool) -> MenuEntry<F, Bind<bool>> {
    MenuEntry::new(
        root,
        label,
        MenuItem {
            disabled,
            ..MenuItem::default()
        },
        Bind::default(),
    )
}
pub(crate) fn menu_radio_item<F>(root: Div, label: &str, value: &str, disabled: bool) -> MenuEntry<F, String> {
    MenuEntry::new(
        root,
        label,
        MenuItem {
            disabled,
            ..MenuItem::default()
        },
        value.to_owned(),
    )
}
pub(crate) fn menu_sub_trigger<F: 'static>(root: Div, label: &str, item: MenuItem) -> MenuTrigger<SubScope<F>> {
    let label: Rc<str> = label.into();
    MenuTrigger::new(root, move |scope: SubScope<F>, node| {
        let menu = scope.0;
        let root = node.with_interaction(|d, i| menu_lit(d, use_theme(), item, move || i.focused() || menu.is_open()));
        menu.sub_trigger(root, label.clone(), item.availability())
    })
}
pub(crate) fn sub_panel<F: Copy + 'static>(root: Div) -> MenuPanel<SubScope<F>> {
    MenuPanel::new(
        root,
        MenuPlace::Tracked(|scope: SubScope<F>| Positioning::Anchored {
            side: scope.0.sub_side(),
            align: SideAlign::Start,
            offset: 0.0,
            fit_height: false,
            match_width: false,
        }),
        |scope| scope.0,
    )
}

// ── The dropdown menu ──

/// The dropdown menu's root (`DropdownMenu`): the anchor its content opens
/// against. Give it a [`dropdown_menu_trigger`] and a [`dropdown_menu_content`].
#[must_use]
pub fn dropdown_menu() -> ScopedMenu<DropdownMenu> {
    ScopedMenu::new(
        div().named("dropdown-menu").display(Display::Flex).inline(true),
        |props| {
            let options = props.options();
            DropdownMenu::new(gui::component::once::use_model(props.open), options)
        },
    )
}

/// Make `trigger` (usually a button) toggle the menu (`DropdownMenuTrigger as-child`).
/// Give `trigger` its children first: a [`Button`](crate::Button) decides
/// its padding from them as it becomes the box.
#[must_use]
#[track_caller]
pub fn dropdown_menu_trigger(trigger: impl Into<Div>) -> MenuTrigger<DropdownMenu> {
    MenuTrigger::new(trigger.into(), |dd: DropdownMenu, node| {
        dd.trigger(node, Availability::Enabled)
    })
}

/// The floating panel (`DropdownMenuContent`, `side-offset 4`): below the
/// trigger (the other side when only that has room), centred on it unless
/// told otherwise, no taller than the room there. Add groups, items, labels
/// and separators with `.child`.
#[must_use]
#[track_caller]
pub fn dropdown_menu_content() -> MenuPanel<DropdownMenu> {
    let t = use_theme();
    let design = crate::use_design();
    let panel = crate::base_parts::frame(menu_surface(t), move |style| {
        style
            .min_width(design.menu().min_width)
            .padding(design.menu_panel_padding())
    });
    MenuPanel::new(
        popper(
            panel
                .named("dropdown-menu-content")
                .overflow_y(Overflow::Scroll)
                .overflow_x(Overflow::Hidden)
                .shadow(move || t.shadow(design.elevation().popup.shadow)),
            Origin::Anchor,
        ),
        MenuPlace::Anchored {
            side: Side::Bottom,
            align: SideAlign::Center,
            offset: 4.0,
            fit_height: true,
        },
        DropdownMenu::menu,
    )
}

/// A group of items (`DropdownMenuGroup`, `role=group`).
#[must_use]
pub fn dropdown_menu_group() -> MenuGroup<DropdownMenu> {
    MenuGroup::new(div().named("dropdown-menu-group"))
}

/// A group of radio items, their chosen value its own (`default_value`) or
/// the caller's (`model`, `v-model`).
#[must_use]
pub fn dropdown_menu_radio_group() -> MenuChoices<DropdownMenu> {
    MenuChoices::new(div().named("dropdown-menu-radio-group"))
}

/// An item identified (and typed ahead) by `id`; add its icon, label and
/// shortcut with `.child`, what picking it does with `.on_select`. Icons
/// take `text-muted-foreground` from the caller, as shadcn's `[&_svg]` rule
/// gives them.
#[must_use]
#[track_caller]
pub fn dropdown_menu_item(id: &str, item: MenuItem) -> MenuEntry<DropdownMenu, ()> {
    let t = use_theme();
    menu_item(menu_row_base(t, item).named("dropdown-menu-item"), id, item)
}

/// A checkbox item labelled `label`, its own (`default_checked`) or bound to
/// the caller's (`model`, `v-model`); picking it toggles.
#[must_use]
#[track_caller]
pub fn dropdown_menu_checkbox_item(label: &str, disabled: bool) -> MenuEntry<DropdownMenu, Bind<bool>> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_checkbox_item(
        menu_row_base(t, item)
            .named("dropdown-menu-checkbox-item")
            .padding_left(32.0)
            .padding_right(8.0)
            .child(label.to_owned()),
        label,
        disabled,
    )
}

/// A radio item setting its group's value to `value`.
#[must_use]
#[track_caller]
pub fn dropdown_menu_radio_item(label: &str, value: &str, disabled: bool) -> MenuEntry<DropdownMenu, String> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_radio_item(
        menu_row_base(t, item)
            .named("dropdown-menu-radio-item")
            .padding_left(32.0)
            .padding_right(8.0)
            .child(label.to_owned()),
        label,
        value,
        disabled,
    )
}

/// `px-2 py-1.5 text-sm font-medium data-[inset]:pl-8`.
#[must_use]
pub fn dropdown_menu_label(label: &str, inset: bool) -> Div {
    div()
        .named("dropdown-menu-label")
        .padding_x(8.0)
        .padding_y(6.0)
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
        .when(inset, |d| d.padding_left(32.0))
        .child(label.to_owned())
}

/// Draw a separator between groups of menu rows.
#[must_use]
pub fn dropdown_menu_separator() -> Div {
    menu_item_separator(use_theme()).named("dropdown-menu-separator")
}

/// Show a shortcut hint aligned at the end of the row.
#[must_use]
pub fn dropdown_menu_shortcut(keys: &str) -> Text {
    menu_shortcut(use_theme(), keys).named("dropdown-menu-shortcut")
}

/// A submenu (`DropdownMenuSub`): give it a [`dropdown_menu_sub_trigger`]
/// and a [`dropdown_menu_sub_content`].
#[must_use]
#[track_caller]
pub fn dropdown_menu_sub() -> Submenu<DropdownMenu> {
    Submenu::new(div().named("dropdown-menu-sub"))
}

/// The row opening its submenu, whose content opens on the inline end. Its
/// chevron is muted, as the item's `[&_svg]` rule makes it.
#[must_use]
#[track_caller]
pub fn dropdown_menu_sub_trigger(label: &str, item: MenuItem) -> MenuTrigger<SubScope<DropdownMenu>> {
    let t = use_theme();
    menu_sub_trigger(
        menu_row_base(t, item)
            .named("dropdown-menu-sub-trigger")
            .child(label.to_owned())
            .child(
                icon(Icon::ChevronRight)
                    .margin_left(Length::Auto)
                    .text_color(move || t.color(ColorRole::MutedForeground)),
            ),
        label,
        item,
    )
}

/// A submenu's panel: as the content, with `shadow-lg` and `overflow-hidden`.
#[must_use]
#[track_caller]
pub fn dropdown_menu_sub_content() -> MenuPanel<SubScope<DropdownMenu>> {
    let t = use_theme();
    let design = crate::use_design();
    sub_panel(popper(
        menu_box(t)
            .named("dropdown-menu-sub-content")
            .overflow(Overflow::Hidden)
            .shadow(move || t.shadow(design.elevation().submenu.shadow)),
        Origin::Anchor,
    ))
}
impl<F> Fluent for ScopedMenu<F> {}
impl<F> Styled for ScopedMenu<F> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<Interaction> {
        self.root.node_interaction()
    }
}

#[cfg(test)]
mod getter_tests {
    use super::*;
    #[test]
    fn getter_wrapper_tracks_external_check_state_and_only_requests_changes() {
        let owner = gui::Scope::new();
        owner.run(|| {
            let shown = gui::Signal::new(false);
            let requested = gui::Signal::new(None);
            let entry = dropdown_menu_checkbox_item("Option", false)
                .checked(move || shown.get())
                .on_change(move |v| requested.set(Some(v)));
            let model = gui::component::once::use_model(entry.value);
            for seed in gui::testing::seeds(16, &[0, 1]) {
                let value = seed % 2 == 0;
                shown.set(value);
                assert_eq!(model.get(), Some(value));
                model.set(!value);
                assert_eq!(requested.get(), Some(!value));
                assert_eq!(model.get(), Some(value));
            }
        });
        owner.dispose();
    }
}
