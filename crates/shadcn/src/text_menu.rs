//! The bar over what a finger or a pen selected in a text input: Cut, Copy,
//! Paste and Select all, as a phone's own text fields have it
//! ([`gui::text_menu()`]). Place it once, last in the window's tree beside its
//! toaster: every text input of the window is served by it.
//!
//! It sits above the selection, below it when there is no room, inside the
//! window's sides. It takes no focus, so the input keeps its own and a phone
//! its keyboard, and a press in it is outside no open layer: a dialog whose
//! input it serves stays open.

use gui::prelude::*;
use gui::{Dismiss, DismissPolicy, Div, Element, Layer, Positioning, Side, SideAlign, TextMenu, deferred, div};

use crate::theme::{ColorRole, use_theme};

/// Between the bar and the selection.
const GAP: f32 = 8.0;

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Command {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Command {
    fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::SelectAll => "Select all",
        }
    }

    fn run(self, menu: &TextMenu) {
        match self {
            Self::Cut => menu.cut(),
            Self::Copy => menu.copy(),
            Self::Paste => menu.paste(),
            Self::SelectAll => menu.select_all(),
        }
    }
}

/// What `menu` offers, in a phone's order.
fn commands(menu: &TextMenu) -> Vec<Command> {
    let copies = menu.has_selection() && menu.copyable();
    [
        (copies && menu.editable(), Command::Cut),
        (copies, Command::Copy),
        (menu.editable(), Command::Paste),
        (menu.can_select_all(), Command::SelectAll),
    ]
    .into_iter()
    .filter_map(|(offered, command)| offered.then_some(command))
    .collect()
}

/// The bar, shown while a selection made by touch has a menu.
#[must_use]
pub fn text_menu_bar() -> Element {
    let offered = || gui::text_menu().map(|m| commands(&m)).unwrap_or_default();
    gui::component::show(
        move || !offered().is_empty(),
        move || {
            let bounds = || gui::text_menu().map(|m| m.bounds()).unwrap_or_default();
            let selection = div()
                .pass_through()
                .position(Position::Absolute)
                .left(move || px(bounds().x))
                .top(move || px(bounds().y))
                .width(move || px(bounds().width))
                .height(move || px(bounds().height))
                .child(deferred(
                    Positioning::Anchored {
                        side: Side::Top,
                        align: SideAlign::Center,
                        offset: GAP,
                        match_width: false,
                        fit_height: false,
                    },
                    bar().children([gui::component::each(offered, |c| *c, |c| button(c.key()))]),
                ));
            deferred(
                Positioning::Fill,
                div().size(pct(100.0)).pass_through().child(selection),
            )
        },
    )
    .into_element()
}

fn close() {
    if let Some(menu) = gui::untrack(gui::text_menu) {
        menu.close();
    }
}

fn bar() -> Div {
    let t = use_theme();
    div()
        .named("text-menu")
        .display(Display::Flex)
        .align_items(Align::Center)
        .background(move || t.color(ColorRole::Popover))
        .text_color(move || t.color(ColorRole::PopoverForeground))
        .text_size(14.0)
        .line_height(20.0)
        .radius(11.0)
        .border(1.0)
        .border_color(move || t.color(ColorRole::Border))
        .layer(
            Layer::new()
                .branch()
                .dismiss(DismissPolicy::DEFAULT.focus_outside(false))
                .on_dismiss(|_| {
                    close();
                    Dismiss::Close
                }),
        )
}

fn button(command: Command) -> Element {
    let t = use_theme();
    let hovered = gui::Signal::new(false);
    div()
        .role(gui::Role::Button)
        .focusable()
        .tab_stop(false)
        .focus_on_press(|_| false)
        .cursor(gui::Cursor::Pointer)
        .padding_x(12.0)
        .padding_y(9.0)
        .radius(9.0)
        .on_hover(move |on| hovered.set(on))
        .background(move || hovered.get().then(|| t.color(ColorRole::Accent)))
        .child(command.label())
        .on_click(move |_| {
            if let Some(menu) = gui::untrack(gui::text_menu) {
                command.run(&menu);
            }
        })
        .into_element()
}
