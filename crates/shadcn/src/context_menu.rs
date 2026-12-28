//! Context menu (`ui/context-menu`): a menu opened by a right click (or a
//! long press, or the context-menu key), at the pointer. Its behaviour is
//! `primitives`' ([`primitives::context_menu::ContextMenu`] on the menu
//! engine); the parts draw it (see [`mod@crate::dropdown_menu`]).
//!
//! The parts nest as in Vue: [`context_menu`](fn@crate::context_menu) keeps whether it is open
//! (`on_open_change` hears it) and where it opened; it holds the
//! [`context_menu_trigger`] area and the [`context_menu_content`].

use crate::dropdown_menu::{MenuPanel, MenuTrigger, ScopedMenu};
use gui::prelude::*;
use gui::{Bind, Div, Icon, Text, div, icon};

use primitives::Availability;
/// The family of a context menu's parts, as [`MenuPanel`] and [`MenuEntry`] name it.
pub use primitives::context_menu::ContextMenu;

use crate::dropdown_menu::{
    MenuChoices, MenuEntry, MenuGroup, MenuItem, MenuPlace, SubScope, Submenu, menu_box, menu_checkbox_item, menu_item,
    menu_item_separator, menu_radio_item, menu_row_base, menu_shortcut, menu_sub_trigger, sub_panel,
};
use gui::style::Origin;

use crate::motion::popper;
use crate::theme::{ColorRole, use_theme};

/// The context menu's root (`ContextMenu`): give it a
/// [`context_menu_trigger`] area and a [`context_menu_content`]. Radix's root
/// adds no box, so the area lays out as its parent's child: the root is a
/// column that stretches the area across its width.
#[must_use]
pub fn context_menu() -> ScopedMenu<ContextMenu> {
    ScopedMenu::new(
        div()
            .named("context-menu")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column),
        |props| {
            let menu = ContextMenu::new(
                gui::component::once::use_model(props.open_bind().clone()),
                props.options(),
            );
            match props.press_open_delay {
                Some(delay) => menu.press_open_delay(delay),
                None => menu,
            }
        },
    )
}

/// The area a right click, a long press or the context-menu key opens the
/// menu in, at the pointer (`ContextMenuTrigger as-child`); a primary press
/// inside it closes the menu, as it is outside the content.
#[must_use]
#[track_caller]
pub fn context_menu_trigger(area: Div) -> MenuTrigger<ContextMenu> {
    MenuTrigger::new(area, |menu: ContextMenu, node| menu.area(node, Availability::Enabled))
}

/// The floating panel at the pointer: `bg-popover min-w-[8rem]
/// overflow-y-auto rounded-md border p-1 shadow-md`; add items with `.child`.
#[must_use]
#[track_caller]
pub fn context_menu_content() -> MenuPanel<ContextMenu> {
    let t = use_theme();
    let design = crate::use_design();
    MenuPanel::new(
        popper(
            menu_box(t)
                .named("context-menu-content")
                .overflow_y(Overflow::Scroll)
                .overflow_x(Overflow::Hidden)
                .shadow(move || t.shadow(design.elevation().popup.shadow)),
            Origin::CENTER,
        ),
        MenuPlace::Tracked(ContextMenu::positioning),
        ContextMenu::menu,
    )
}

/// Groups context-menu entries into one scoped child.
#[must_use]
pub fn context_menu_group() -> MenuGroup<ContextMenu> {
    MenuGroup::new(div().named("context-menu-group"))
}

/// A group of radio items, their chosen value its own (`default_value`) or
/// the caller's (`model`).
#[must_use]
pub fn context_menu_radio_group() -> MenuChoices<ContextMenu> {
    MenuChoices::new(div().named("context-menu-radio-group"))
}

/// An item identified (and typed ahead) by `id`; add its icon, label and
/// shortcut with `.child`, what picking it does with `.on_select`.
#[must_use]
#[track_caller]
pub fn context_menu_item(id: &str, item: MenuItem) -> MenuEntry<ContextMenu, ()> {
    let t = use_theme();
    menu_item(menu_row_base(t, item).named("context-menu-item"), id, item)
}

/// A checkbox item labelled `label`; picking it toggles.
#[must_use]
#[track_caller]
pub fn context_menu_checkbox_item(label: &str, disabled: bool) -> MenuEntry<ContextMenu, Bind<bool>> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_checkbox_item(
        menu_row_base(t, item)
            .named("context-menu-checkbox-item")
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
pub fn context_menu_radio_item(label: &str, value: &str, disabled: bool) -> MenuEntry<ContextMenu, String> {
    let t = use_theme();
    let item = MenuItem {
        disabled,
        ..MenuItem::default()
    };
    menu_radio_item(
        menu_row_base(t, item)
            .named("context-menu-radio-item")
            .padding_left(32.0)
            .padding_right(8.0)
            .child(label.to_owned()),
        label,
        value,
        disabled,
    )
}

/// `text-foreground px-2 py-1.5 text-sm font-medium data-[inset]:pl-8`.
#[must_use]
pub fn context_menu_label(label: &str, inset: bool) -> Div {
    let t = use_theme();
    div()
        .named("context-menu-label")
        .text_color(move || t.color(ColorRole::Foreground))
        .padding_x(8.0)
        .padding_y(6.0)
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
        .when(inset, |d| d.padding_left(32.0))
        .child(label.to_owned())
}

/// Draws a themed divider between context-menu sections.
#[must_use]
pub fn context_menu_separator() -> Div {
    menu_item_separator(use_theme()).named("context-menu-separator")
}

/// Builds the context menu shortcut displaying the supplied key sequence.
#[must_use]
pub fn context_menu_shortcut(keys: &str) -> Text {
    menu_shortcut(use_theme(), keys).named("context-menu-shortcut")
}

/// A submenu (`ContextMenuSub`): give it a [`context_menu_sub_trigger`] and
/// a [`context_menu_sub_content`].
#[must_use]
#[track_caller]
pub fn context_menu_sub() -> Submenu<ContextMenu> {
    Submenu::new(div().named("context-menu-sub"))
}

/// The row opening its submenu (`data-[state=open]:bg-accent`, no gap,
/// chevron in the text colour); the content opens on the inline end.
#[must_use]
#[track_caller]
pub fn context_menu_sub_trigger(label: &str, item: MenuItem) -> MenuTrigger<SubScope<ContextMenu>> {
    let t = use_theme();
    menu_sub_trigger(
        menu_row_base(t, item)
            .named("context-menu-sub-trigger")
            .gap(0.0)
            .child(label.to_owned())
            .child(icon(Icon::ChevronRight).margin_left(Length::Auto)),
        label,
        item,
    )
}

/// A submenu's panel: as the content, with `shadow-lg` and `overflow-hidden`.
#[must_use]
#[track_caller]
pub fn context_menu_sub_content() -> MenuPanel<SubScope<ContextMenu>> {
    let t = use_theme();
    let design = crate::use_design();
    sub_panel(popper(
        menu_box(t)
            .named("context-menu-sub-content")
            // Lyra keeps a layout border on the context submenu.
            .border(1.0)
            .ring(None)
            .overflow(Overflow::Hidden)
            .shadow(move || t.shadow(design.elevation().submenu.shadow)),
        Origin::CENTER,
    ))
}
