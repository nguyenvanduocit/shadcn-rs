//! Context chips: what the agent will read with the next message (files, a folder, a selection, a link, the current
//! page, an image), for the composer's header slot. A list named "Attached context"; each chip reads its kind first
//! ("Selection: billing.ts L118-164"). With `on_remove`, each has a remove button ("Remove billing.ts from context")
//! whose hit area reaches 44 px without growing the chip; past `max` chips the rest fold into a "+3" button ("Show 3
//! more") that opens a popover with them.
//!
//! Chips enter from 0.97 over 150 ms and leave to 0.96 over 140 ms; after a removal focus moves to the next chip's
//! remove button (the previous one's at the end).

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Element, FocusHandle, Icon, Role, Signal, div, icon, text_bound};

use super::files::call;
use super::glyphs;
use super::picker_parts::{chip_in, chip_out};
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a chip points at: picks its glyph and its spoken prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ContextKind {
    /// A file.
    #[default]
    File,
    /// A folder.
    Folder,
    /// A selection in a file.
    Selection,
    /// A link.
    Url,
    /// The page being looked at.
    Page,
    /// An image.
    Image,
}

impl ContextKind {
    /// Said before the chip's name: "Selection".
    #[must_use]
    pub const fn spoken(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Folder => "Folder",
            Self::Selection => "Selection",
            Self::Url => "Link",
            Self::Page => "Page",
            Self::Image => "Image",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::File => Icon::FileText,
            Self::Folder => Icon::Folder,
            Self::Selection => glyphs::text_select(),
            Self::Url => glyphs::link(),
            Self::Page => glyphs::app_window(),
            Self::Image => Icon::Image,
        }
    }
}

/// One piece of context.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContextItem {
    /// Its id, as `on_remove` hears it.
    pub id: String,
    /// What it is.
    pub kind: ContextKind,
    /// Its name: billing.ts.
    pub label: String,
    /// A detail after the name: L118-164.
    pub detail: Option<String>,
    /// Its full path or address, as the chip's tooltip.
    pub title: Option<String>,
    /// A glyph in place of the kind's.
    pub icon: Option<Icon>,
}

impl ContextItem {
    setters!(detail: Option<String>, title: Option<String>, icon: Option<Icon>);

    /// Item `id` of `kind` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ContextKind, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            detail: None,
            title: None,
            icon: None,
        }
    }

    /// What a reader hears: "Selection: billing.ts L118-164".
    #[must_use]
    pub fn spoken(&self) -> String {
        match &self.detail {
            Some(d) => format!("{}: {} {d}", self.kind.spoken(), self.label),
            None => format!("{}: {}", self.kind.spoken(), self.label),
        }
    }
}

/// What the chips show.
#[derive(Clone)]
#[non_exhaustive]
pub struct ContextChipsProps {
    /// The items (a value or a closure).
    pub items: Value<Vec<ContextItem>>,
    /// Chips shown before the rest fold into "+3".
    pub max: usize,
    /// The list's name.
    pub label: String,
    /// Shows remove buttons; hears the id removed.
    pub on_remove: Option<Callback<String>>,
}

impl Default for ContextChipsProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            max: 3,
            label: "Attached context".to_owned(),
            on_remove: None,
        }
    }
}

impl ContextChipsProps {
    setters!(max: usize, label: String);

    /// Set [`items`](Self::items): a value or a closure.
    #[must_use]
    pub fn items<M>(mut self, items: impl IntoValue<Vec<ContextItem>, M>) -> Self {
        self.items = items.into_value();
        self
    }

    /// Set [`on_remove`](Self::on_remove).
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }
}

/// The chips of the context the next message carries.
#[must_use]
pub fn context_chips(props: ContextChipsProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let ContextChipsProps {
            items,
            max,
            label,
            on_remove,
        } = props;
        let all = gui::Computed::new(move || crate::read(&items));
        // The chip whose remove button takes focus once a removal has left.
        let focus_next: Signal<Option<String>> = Signal::new(None);
        let removable = on_remove.is_some();
        let remove = move |id: String| {
            let next = all.with_untracked(|v| {
                let at = v.iter().position(|i| i.id == id)?;
                at.checked_add(1)
                    .and_then(|n| v.get(n))
                    .or_else(|| at.checked_sub(1).and_then(|p| v.get(p)))
                    .map(|i| i.id.clone())
            });
            focus_next.set(next);
            call(on_remove.as_ref(), id);
        };
        let chip_row = move |row: Row<ContextItem, String>| chip(c, row, removable.then(|| remove.clone()), focus_next);
        let shown_row = chip_row.clone();
        let rest = move || all.with(|v| v.iter().skip(max).cloned().collect::<Vec<_>>());
        let more = move || all.with(Vec::len).saturating_sub(max);
        let overflow = div()
            .named("context-chips-more")
            .focusable()
            .role(Role::Button)
            .aria_label(move || Some(format!("Show {} more", more())))
            .with_interaction(|d, i| {
                d.background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            })
            .display(Display::Flex)
            .align_items(Align::Center)
            .height(24.0)
            .padding_x(6.0)
            .radius(move || c.get().radius.sm)
            .border(1.0)
            .border_color(move || c.get().border)
            .text_size(12.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .cursor(Cursor::Pointer)
            .child(gui::text_bound(move || format!("+{}", more())));
        div()
            .named("context-chips")
            .role(Role::List)
            .aria_label(label)
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Center)
            .gap(4.0)
            .min_width(0.0)
            .child(each(
                move || all.with(|v| v.iter().take(max).cloned().collect::<Vec<_>>()),
                |i: &ContextItem| i.id.clone(),
                shown_row,
            ))
            .child(show(
                move || more() > 0,
                move || {
                    let row = chip_row.clone();
                    div().role(Role::ListItem).child(popover(overflow.clone(), move |p| {
                        p.align(gui::SideAlign::Start).padding(6.0).child(
                            div()
                                .named("context-chips-rest")
                                .role(Role::List)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(4.0)
                                .child(each(rest, |i: &ContextItem| i.id.clone(), row)),
                        )
                    }))
                },
            ))
            .into_element()
    })
    .into_element()
}

/// One chip: glyph, name, detail and, when removable, its remove button. `row` is the chip's `each` row: its key is
/// the id, and everything else is read through the row inside bindings, so new data under the same id updates the
/// chip in place.
fn chip(
    c: ChatcnHandle,
    row: Row<ContextItem, String>,
    remove: Option<impl Fn(String) + 'static>,
    focus_next: Signal<Option<String>>,
) -> Div {
    let handle = FocusHandle::new();
    let id = row.key();
    let mine = id.clone();
    gui::watch(
        move || focus_next.get(),
        move |next, _| {
            if next.as_deref() == Some(mine.as_str()) {
                handle.focus();
                focus_next.set(None);
            }
        },
    );
    let has_remove = remove.is_some();
    let el = div()
        .named("context-chip")
        .role(Role::ListItem)
        .aria_label(move || Some(row.with_item(ContextItem::spoken)))
        .aria_description(move || row.with_item(|i| i.title.clone().unwrap_or_default()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .height(24.0)
        .max_width(224.0)
        .min_width(0.0)
        .padding_left(6.0)
        .padding_right(if has_remove { 2.0 } else { 8.0 })
        .radius(move || c.get().radius.sm)
        .background(move || c.get().fill)
        .border(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .animation(chip_in())
        .exit_animation(chip_out())
        .child(
            div()
                .aria_hidden(true)
                .flex_shrink(0.0)
                .icon_size(14.0)
                .text_color(move || c.get().fg_subtle)
                .child(dynamic_view(
                    move || row.with_item(|i| i.icon.unwrap_or_else(|| i.kind.glyph())),
                    |g: &Icon| icon(*g),
                )),
        )
        .child(
            text_bound(move || row.with_item(|i| i.label.clone()))
                .min_width(0.0)
                .truncate(true)
                .font_weight(500)
                .text_color(move || c.get().fg),
        )
        .child(show(
            move || row.with_item(|i| i.detail.is_some()),
            move || text_bound(move || row.with_item(|i| i.detail.clone().unwrap_or_default())).flex_shrink(0.0),
        ));
    match remove {
        Some(remove) => el.child(remove_button(
            c,
            move || row.with_item(|i| i.label.clone()),
            handle,
            move || remove(id.clone()),
        )),
        None => el,
    }
}

/// The remove button: 20 px, a 44 px hit area.
fn remove_button(
    c: ChatcnHandle,
    name: impl Fn() -> String + 'static,
    handle: FocusHandle,
    on: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    div()
        .named("context-chip-remove")
        .interaction(i)
        .track_focus(handle)
        .role(Role::Button)
        .aria_label(move || Some(format!("Remove {} from context", name())))
        .size(20.0)
        .flex_shrink(0.0)
        .hit_slop(12.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.xs)
        .icon_size(12.0)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            if i.hovered() || i.focus_visible() {
                c.get().fg
            } else {
                c.get().fg_faint
            }
        })
        .background(move || i.hovered().then(|| c.get().fill_active))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| on())
        .child(icon(Icon::X))
}
