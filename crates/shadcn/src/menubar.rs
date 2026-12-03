//! Menubar (`ui/menubar`): a row of menus, at most one open; once one is
//! open, pointing at another trigger opens that one, and ArrowLeft or
//! ArrowRight in a menu moves to its neighbour. Its behaviour is
//! `primitives`' ([`primitives::menubar::Menubar`] on the menu engine); the
//! parts draw it (see [`mod@crate::dropdown_menu`]).
//!
//! The parts nest as in Vue: [`menubar`](fn@crate::menubar) keeps which menu is open (reka's
//! `modelValue`, the open menu's value or `""`), its own or the caller's
//! (`model`); each [`menubar_menu`] holds a trigger and its content, and is
//! open while the bar's value is its own.

use gui::prelude::*;
use gui::{Bind, Div, Icon, Model, Text, div, icon};

use primitives::Availability;
use primitives::Wrap;
use primitives::menu::MenuOptions;
use primitives::menubar::{Menubar, MenubarMenu};

use crate::dropdown_menu::{
    MenuChoices, MenuEntry, MenuGroup, MenuItem, MenuPlace, SubScope, Submenu, menu_box, menu_checkbox_item, menu_item,
    menu_item_separator, menu_radio_item, menu_row_base, menu_shortcut, menu_sub_trigger, sub_panel,
};
use gui::style::Origin;
use gui::{Side, SideAlign};

use crate::dropdown_menu::{MenuPanel, MenuTrigger};
use crate::motion::{popper, popper_in};
use crate::theme::{ColorRole, use_theme};

/// What [`menubar`] is given: which menu is open (`""`: none), and what
/// the keys do past the first or last trigger.
#[derive(Clone)]
pub struct MenubarRoot {
    value: Bind<String>,
    wrap: Wrap,
    menus: Vec<BarMenu>,
}

impl MenubarRoot {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, menu: BarMenu) -> Self {
        self.menus.push(menu);
        self
    }
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }
    /// Controls keyboard navigation at the first and last items.
    pub fn wrap(mut self, wrap: Wrap) -> Self {
        self.wrap = wrap;
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl IntoElement for MenubarRoot {
    fn into_element(self) -> gui::Element {
        gui::component::once::component(move || {
            let t = crate::use_theme();
            let design = crate::use_design();
            let bar = Menubar::new(gui::component::once::use_model(self.value), self.wrap);
            bar.root(gui::row(|lay| {
                for menu in self.menus {
                    lay.hug(menu.build(bar));
                }
            }))
            .named("menubar")
            .background(move || t.color(ColorRole::Background))
            .height(move || design.menubar().height)
            .align_items(Align::Center)
            .gap(move || design.menubar().gap)
            .radius(move || t.corner(design.menubar().corner))
            .border(1.0)
            .border_color(move || t.color(ColorRole::Border))
            .padding(move || design.menubar().padding)
            .shadow(move || t.shadow(design.elevation().control))
        })
        .into_element()
    }
}

/// Starts a menu bar whose keyboard traversal stops at the ends by default.
#[must_use]
pub fn menubar() -> MenubarRoot {
    MenubarRoot {
        value: Bind::default(),
        wrap: Wrap::Stop,
        menus: Vec::new(),
    }
}

/// Collects the trigger and entries for one menu in a menubar.
#[derive(Clone, Default)]
pub struct BarMenu {
    value: Option<String>,
    parts: Vec<crate::dropdown_menu::MenuSlot<MenubarMenu>>,
}

impl BarMenu {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, part: impl Into<crate::dropdown_menu::MenuSlot<MenubarMenu>>) -> Self {
        self.parts.push(part.into());
        self
    }
    /// Assigns the string that identifies this menu in the menubar selection model.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
    fn build(self, bar: Menubar) -> gui::Element {
        gui::component::once::component(move || {
            let value = self
                .value
                .unwrap_or_else(|| format!("menubar-menu-{}", gui::engine::unique_id(&NEXT_MENU)));
            let menu = MenubarMenu::new(bar, value, MenuOptions::DEFAULT);
            div()
                .named("menubar-menu")
                .display(Display::Flex)
                .children(self.parts.into_iter().map(|part| part.build(menu)))
        })
        .into_element()
    }
}

static NEXT_MENU: gui::engine::IdKind = gui::engine::IdKind::new("menubar menu");

/// Starts one top-level menu to populate with its trigger and entries.
#[must_use]
pub fn menubar_menu() -> BarMenu {
    BarMenu::default()
}

/// A menu's trigger, `label` (`align start, side-offset 8` for its content),
/// lit while focused or open. Pressing it opens its menu; pointing at it
/// while another menu is open switches to it.
#[must_use]
#[track_caller]
pub fn menubar_trigger(label: &str) -> MenuTrigger<MenubarMenu> {
    let design = crate::use_design();
    let theme = crate::use_theme();
    let role = move || design.menubar().trigger_text;
    let root = div()
        .provide_content(theme.bind_text(role))
        .named("menubar-trigger")
        .display(Display::Flex)
        .align_items(Align::Center)
        .radius(move || theme.corner(design.menubar().trigger_corner))
        .padding_x(move || design.menubar().trigger_padding[0])
        .padding_y(move || design.menubar().trigger_padding[1])
        .child(crate::theme::handle::role_label(label, role));
    let label = label.to_owned();
    MenuTrigger::new(root, move |menu: MenubarMenu, root| {
        let t = crate::use_theme();
        let root = root.with_interaction(|d, i| {
            d.background(move || (i.focused() || menu.is_open()).then(|| t.color(ColorRole::Accent)))
                .text_color(move || (i.focused() || menu.is_open()).then(|| t.color(ColorRole::AccentForeground)))
        });
        menu.trigger(root, label.clone(), Availability::Enabled)
    })
}

/// The floating panel below its trigger (`align start, side-offset 8`):
/// `bg-popover min-w-[12rem] overflow-hidden rounded-md border p-1
/// shadow-md`; add items with `.child`.
#[must_use]
#[track_caller]
pub fn menubar_content() -> MenuPanel<MenubarMenu> {
    let t = use_theme();
    let design = crate::use_design();
    MenuPanel::new(
        // No `animate-out` in its classes: it closes at once.
        popper_in(
            menu_box(t)
                .named("menubar-content")
                .min_width(192.0)
                .overflow(Overflow::Hidden)
                .shadow(move || t.shadow(design.elevation().popup.shadow)),
            Origin::Anchor,
        ),
        MenuPlace::Anchored {
            side: Side::Bottom,
            align: SideAlign::Start,
            offset: 8.0,
            fit_height: false,
        },
        MenubarMenu::menu,
    )
}

/// Groups entries belonging to the same top-level menu.
#[must_use]
pub fn menubar_group() -> MenuGroup<MenubarMenu> {
    MenuGroup::new(div().named("menubar-group"))
}

/// A group of radio items, their chosen value its own (`default_value`) or
/// the caller's (`model`).
#[must_use]
pub fn menubar_radio_group() -> MenuChoices<MenubarMenu> {
    MenuChoices::new(div().named("menubar-radio-group"))
}

/// An item identified (and typed ahead) by `id`; add its icon, label and
/// shortcut with `.child`, what picking it does with `.on_select`.
#[must_use]
#[track_caller]
pub fn menubar_item(id: &str, item: MenuItem) -> MenuEntry<MenubarMenu, ()> {
    let t = use_theme();
    menu_item(menu_row_base(t, item).named("menubar-item"), id, item)
}

/// A checkbox item labelled `label` (`rounded-xs`); picking it toggles.
#[must_use]
#[track_caller]
pub fn menubar_checkbox_item(label: &str, disabled: bool) -> MenuEntry<MenubarMenu, Bind<bool>> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_checkbox_item(
        menu_row_base(t, item)
            .named("menubar-checkbox-item")
            .radius(2.0)
            .padding_left(32.0)
            .padding_right(8.0)
            .child(label.to_owned()),
        label,
        disabled,
    )
}

/// A radio item setting its group's value to `value` (`rounded-xs`).
#[must_use]
#[track_caller]
pub fn menubar_radio_item(label: &str, value: &str, disabled: bool) -> MenuEntry<MenubarMenu, String> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_radio_item(
        menu_row_base(t, item)
            .named("menubar-radio-item")
            .radius(2.0)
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
pub fn menubar_label(label: &str, inset: bool) -> Div {
    div()
        .named("menubar-label")
        .padding_x(8.0)
        .padding_y(6.0)
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
        .when(inset, |d| d.padding_left(32.0))
        .child(label.to_owned())
}

/// Draws a themed divider between groups of menu entries.
#[must_use]
pub fn menubar_separator() -> Div {
    menu_item_separator(use_theme()).named("menubar-separator")
}

/// Builds the menubar shortcut displaying the supplied key sequence.
#[must_use]
pub fn menubar_shortcut(keys: &str) -> Text {
    menu_shortcut(use_theme(), keys).named("menubar-shortcut")
}

/// A submenu (`MenubarSub`): give it a [`menubar_sub_trigger`] and a
/// [`menubar_sub_content`].
#[must_use]
#[track_caller]
pub fn menubar_sub() -> Submenu<MenubarMenu> {
    Submenu::new(div().named("menubar-sub"))
}

/// The row opening its submenu (`data-[state=open]:bg-accent`, no gap); the
/// content opens on the inline end.
#[must_use]
#[track_caller]
pub fn menubar_sub_trigger(label: &str, item: MenuItem) -> MenuTrigger<SubScope<MenubarMenu>> {
    let t = use_theme();
    menu_sub_trigger(
        menu_row_base(t, item)
            .named("menubar-sub-trigger")
            .gap(0.0)
            .child(label.to_owned())
            .child(icon(Icon::ChevronRight).margin_left(Length::Auto)),
        label,
        item,
    )
}

/// A submenu's panel: `min-w-[8rem] overflow-hidden shadow-lg`.
#[must_use]
#[track_caller]
pub fn menubar_sub_content() -> MenuPanel<SubScope<MenubarMenu>> {
    let t = use_theme();
    let design = crate::use_design();
    sub_panel(popper(
        menu_box(t)
            .named("menubar-sub-content")
            .overflow(Overflow::Hidden)
            .shadow(move || t.shadow(design.elevation().submenu.shadow)),
        Origin::Anchor,
    ))
}
