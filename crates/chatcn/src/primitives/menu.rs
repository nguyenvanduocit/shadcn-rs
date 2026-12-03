//! chatcn's menu: shadcn's dropdown menu (roving focus, typeahead, submenus, check and radio items, Escape back to
//! the trigger) on the chatcn surface. Rows' corners are the popup's less its 4 px inset, so the curves stay
//! concentric; the highlight is instant (a menu is used too often for an animated hover).
//!
//! ```ignore
//! menu()
//!     .child(menu_trigger(button(ButtonVariant::Outline, ButtonSize::Default).child("Actions")))
//!     .child(menu_content().child(menu_item("Rename", MenuItem::default()).child("Rename").child(menu_shortcut("R"))))
//! ```
//!
//! The parts not listed here (groups, radio groups, submenus) are shadcn's (`shadcn::dropdown_menu_group`, …);
//! they take chatcn's look from the content they sit in.

use gui::prelude::*;
use gui::{Bind, Div, Text};
use shadcn::{MenuEntry, MenuItem, MenuPanel, MenuTrigger, ScopedMenu};

use ::primitives::dropdown_menu::DropdownMenu;

use crate::motion;
use crate::primitives::{POPUP_INSET, popup_surface};
use crate::theme::{Radii, use_chatcn};

/// The menu's root: the anchor its content opens against. Modal by default.
#[must_use]
pub fn menu() -> ScopedMenu<DropdownMenu> {
    shadcn::dropdown_menu()
}

/// Make `trigger` (usually a button) open the menu.
#[must_use]
pub fn menu_trigger(trigger: impl Into<Div>) -> MenuTrigger<DropdownMenu> {
    shadcn::dropdown_menu_trigger(trigger)
}

/// The floating panel on the chatcn surface, below the trigger and aligned to its start.
#[must_use]
pub fn menu_content() -> MenuPanel<DropdownMenu> {
    let panel = shadcn::dropdown_menu_content()
        .align(gui::SideAlign::Start)
        .padding(POPUP_INSET)
        .min_width(192.0);
    motion::popup(popup_surface(panel))
}

/// An item identified (and typed ahead) by `id`: add an icon first and a [`menu_shortcut`] last with `.child`,
/// what picking it does with `.on_select`.
#[must_use]
pub fn menu_item(id: &str, item: MenuItem) -> MenuEntry<DropdownMenu, ()> {
    row(shadcn::dropdown_menu_item(id, item))
}

/// A checkbox item; its check sits in a slot at the row's end, so checking never shifts the label.
#[must_use]
pub fn menu_checkbox_item(label: &str, disabled: bool) -> MenuEntry<DropdownMenu, Bind<bool>> {
    row(shadcn::dropdown_menu_checkbox_item(label, disabled))
}

/// A radio item setting its group's value to `value`.
#[must_use]
pub fn menu_radio_item(label: &str, value: &str, disabled: bool) -> MenuEntry<DropdownMenu, String> {
    row(shadcn::dropdown_menu_radio_item(label, value, disabled))
}

/// A group's label, sentence case, never upper case.
#[must_use]
pub fn menu_label(label: &str) -> Div {
    let c = use_chatcn();
    shadcn::dropdown_menu_label(label, false)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
}

/// A full-bleed hairline between groups.
#[must_use]
pub fn menu_separator() -> Div {
    let c = use_chatcn();
    shadcn::dropdown_menu_separator().background(move || c.get().border)
}

/// A shortcut hint at the row's end, hidden from screen readers: the item's text stays its name.
#[must_use]
pub fn menu_shortcut(keys: &str) -> Text {
    let c = use_chatcn();
    shadcn::dropdown_menu_shortcut(keys).text_color(move || c.get().fg_subtle)
}

/// A row's chatcn look: concentric corners, the quiet fill while highlighted.
fn row<V>(entry: MenuEntry<DropdownMenu, V>) -> MenuEntry<DropdownMenu, V> {
    let c = use_chatcn();
    entry
        .radius(move || Radii::concentric(c.get().radius.lg, POPUP_INSET))
        .text_size(14.0)
}
