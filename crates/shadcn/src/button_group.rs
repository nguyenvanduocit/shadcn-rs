//! Button group (`ui/button-group`): buttons (or an input) joined into one
//! control, with a separator and a text cell to put between them.

use gui::prelude::*;
use gui::{Color, Div, Element, IntoElement, div};

use crate::separator::{Orientation, separator};
use crate::theme::{ColorRole, Tone, use_theme};

/// `items` joined edge to edge: every item but the first loses its leading
/// border and corners, every item but the last its trailing corners
/// (`[&>*:not(:first-child)]:rounded-l-none border-l-0`,
/// `[&>*:not(:last-child)]:rounded-r-none`); an input among them fills the
/// free space (`[&>input]:flex-1`).
#[must_use]
pub fn button_group<E: IntoElement>(orientation: Orientation, items: impl IntoIterator<Item = E>) -> Div {
    let items: Vec<Element> = items.into_iter().map(IntoElement::into_element).collect();
    let last = items.len().saturating_sub(1);
    let joined = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| join(item, orientation, i == 0, i == last));
    root(orientation, joined)
}

/// The items of a button group, including the group's own text and rule.
pub struct ButtonGroupParts<'s> {
    items: Vec<Element>,
    orientation: Orientation,
    brand: crate::part::Brand<'s>,
}

impl ButtonGroupParts<'_> {
    /// Adds the supplied child at this position in the component.
    pub fn child(&mut self, item: impl IntoElement) {
        self.items.push(item.into_element());
    }

    /// Inserts a divider perpendicular to the group’s layout axis.
    pub fn separator(&mut self) {
        let axis = match self.orientation {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        };
        self.child(button_group_separator(axis));
    }

    /// Places non-button content alongside controls in the group’s styled text container.
    pub fn text(
        &mut self,
        build: impl for<'s> FnOnce(
            crate::base_parts::Parts<'s, crate::base_parts::Content>,
        ) -> crate::base_parts::Parts<'s, crate::base_parts::Content>,
    ) {
        self.child(crate::base_parts::build(
            button_group_text(),
            crate::base_parts::Content,
            build,
        ));
    }
}

/// Build a button group with scoped separators and text cells.
///
/// ```compile_fail
/// shadcn::button_group_with(shadcn::Orientation::Horizontal, |group| {
///     group.text(|cell| shadcn::kbd_group().child(cell));
/// });
/// ```
pub fn button_group_with(orientation: Orientation, build: impl for<'s> FnOnce(&mut ButtonGroupParts<'s>)) -> Div {
    let mut parts = ButtonGroupParts {
        items: Vec::new(),
        orientation,
        brand: Default::default(),
    };
    build(&mut parts);
    button_group(orientation, parts.items)
}

/// Groups side by side with a gap between them
/// (`has-[>[data-slot=button-group]]:gap-2`), as a toolbar nests them.
#[must_use]
pub fn button_group_of_groups(orientation: Orientation, groups: impl IntoIterator<Item = Div>) -> Div {
    root(orientation, groups.into_iter().map(IntoElement::into_element)).gap(8.0)
}

/// A rule between two items (`ButtonGroupSeparator`), vertical by default
/// as shadcn's is.
#[must_use]
fn button_group_separator(orientation: Orientation) -> Div {
    let t = use_theme();
    let d = separator(orientation)
        .named("button-group-separator")
        .background(t.bind_ink(Tone::role(ColorRole::Input)))
        .margin(0.0)
        .align_self(Align::Stretch);
    // `data-vertical:my-px data-horizontal:mx-px`: it ends where the buttons' fill does, inside their
    // transparent border.
    match orientation {
        Orientation::Vertical => d.height(Length::Auto).margin_y(1.0),
        Orientation::Horizontal => d.margin_x(1.0),
    }
}

/// A non-interactive cell in a group (a label, a unit); icons in it are
/// `size-4`, as `icon()` makes them.
#[must_use]
fn button_group_text() -> Div {
    let design = crate::design::use_design();
    let t = use_theme();
    div()
        .named("button-group-text")
        .background(t.bind_ink(Tone::role(ColorRole::Muted)))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .radius(8.0)
        .border(1.0)
        .border_color(t.bind_ink(Tone::role(ColorRole::Border)))
        // `cn-button-group-text`: a button's inset (`px-2.5` in vega).
        .padding_x(move || design.spacing().control_x.default_size)
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
        .shadow(
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.05)),
        )
}

/// `flex w-fit items-stretch`.
fn root(orientation: Orientation, items: impl IntoIterator<Item = Element>) -> Div {
    let group = match orientation {
        Orientation::Horizontal => gui::row(|lay| {
            for item in items {
                // A compound input also asks for 100% width. Give it the space
                // between its neighbours after their text and buttons are sized.
                if is_input(&item) || item.name() == Some("input-group") {
                    lay.fill(1.0, item);
                } else {
                    lay.hug(item);
                }
            }
        }),
        Orientation::Vertical => gui::column(|lay| {
            for item in items {
                if is_input(&item) {
                    lay.fill(1.0, item);
                } else {
                    lay.hug(item);
                }
            }
        }),
    };
    group.named("button-group").width(Length::FitContent)
}

fn is_input(item: &Element) -> bool {
    matches!(item, Element::Input(_)) || item.name() == Some("input")
}

fn join(item: Element, orientation: Orientation, first: bool, last: bool) -> Element {
    item.restyle(move |s| {
        let s = match orientation {
            Orientation::Horizontal if !first => {
                let mut s = s.radius_left(0.0);
                s.border_widths.left = 0.0;
                s
            }
            Orientation::Vertical if !first => {
                let mut s = s.radius_top(0.0);
                s.border_widths.top = 0.0;
                s
            }
            _ => s,
        };
        match orientation {
            _ if last => s,
            Orientation::Horizontal => s.radius_right(0.0),
            Orientation::Vertical => s.radius_bottom(0.0),
        }
    })
}
