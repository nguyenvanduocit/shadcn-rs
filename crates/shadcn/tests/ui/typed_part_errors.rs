//! Invalid typed compositions checked by error code on the pinned nightly.

/// ```compile_fail,E0277
/// fn orphan(panel: shadcn::PopoverPanel<'_>) {
///     let _ = gui::div().child(panel);
/// }
///
/// fn main() {}
/// ```
mod popover_panel_without_root {}

/// ```compile_fail,E0277,E0308
/// use gui::div;
///
/// fn main() {
///     let mut escaped = None;
///     let card = shadcn::card(|card| {
///         card.section(|section| {
///             escaped = Some(section.fill(div(), |card| card.content(|part| part.child("escaped"))));
///             div()
///         })
///     });
///     let _ = div().child(card).child(shadcn::kbd_group().child(escaped));
/// }
/// ```
mod card_content_in_sibling {}

/// ```compile_fail,E0277
/// use std::sync::Arc;
///
/// fn main() {
///     let sections = Arc::new(Vec::<shadcn::CommandSection>::new());
///     let items = shadcn::combobox_items(sections, |_, row, _| row);
///     let _ = gui::div().child(items);
/// }
/// ```
mod combobox_items_without_list {}

/// ```compile_fail,E0277,E0061
/// use shadcn::ContentCx;
///
/// fn misplaced(content: ContentCx<Option<String>>) {
///     let _ = content.group(|_| [gui::div()]);
/// }
///
/// fn main() {}
/// ```
mod group_without_label {}

/// ```compile_fail,E0277
/// use shadcn::ContentCx;
///
/// fn misplaced(c: ContentCx<Option<String>>) {
///     let _ = c.item("a", "First").child(c.item("b", "Second"));
/// }
///
/// fn main() {}
/// ```
mod item_in_item {}

/// ```compile_fail,E0277
/// fn main() {
///     let _ = shadcn::dropdown_menu_content().child(shadcn::dropdown_menu_radio_item("A", "a", false));
/// }
/// ```
mod menu_choice_without_group {}

/// ```compile_fail,E0277,E0308
/// use shadcn::*;
///
/// fn wrong_group<'outer, 'inner>(
///     outer: NavigationPanel<'outer>,
///     inner: NavigationPanel<'inner>,
/// ) -> NavigationPanelPart<'inner> {
///     let misplaced = outer.link(navigation_menu_link(false, |()| {}).child("Wrong owner"));
///     inner.group(gui::div(), [misplaced])
/// }
///
/// fn main() {
///     let _outer = navigation_menu_content().body(|outer| {
///         let misplaced = outer.link(navigation_menu_link(false, |()| {}).child("Wrong owner"));
///         navigation_menu().default_value("inner").child(navigation_menu_list().child(
///             navigation_menu_item("inner")
///                 .child(navigation_menu_trigger("Inner"))
///                 .child(navigation_menu_content().child(misplaced)),
///         ))
///     });
/// }
/// ```
mod navigation_link_in_another_panel {}

/// ```compile_fail,E0277
/// use shadcn::{TabsCx, TabsListCx};
///
/// fn misplaced(tabs: TabsCx, list: TabsListCx) {
///     let _ = list.trigger("a", "First").child(tabs.content("b"));
/// }
///
/// fn main() {}
/// ```
mod panel_in_trigger {}

/// ```compile_fail,E0277
/// use gui::IntoElement;
///
/// fn main() {
///     let _ = shadcn::radio_group()
///         .item("plan", |_, _| shadcn::toggle_group_item("bold"))
///         .into_element();
/// }
/// ```
mod toggle_item_in_radio {}

/// ```compile_fail,E0277
/// use shadcn::TabsListCx;
///
/// fn misplaced(list: TabsListCx) {
///     let _ = list.trigger("a", "First").child(list.trigger("b", "Second"));
/// }
///
/// fn main() {}
/// ```
mod trigger_in_trigger {}
