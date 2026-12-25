//! The commands for what is selected in a text input or in a
//! [`gui::SelectionArea`] ([`gui::text_menu()`]).
//! Place [`text_menu_bar`] once, last in the window's tree beside its toaster:
//! every text input and every area of the window is served by it.
//!
//! - **By touch**: a bar with Cut, Copy, Paste and Select all, as a phone's
//!   own text fields have it, and at the caret Select, for the word there:
//!   above the selection, below it when there is no room, inside the window's
//!   sides. An area's text has Copy and Select all,
//!   then the app's own commands ([`gui::SelectionArea::actions`]), on more
//!   lines when they need them.
//!   Look up and Share… (macOS and iOS) end it.
//! - **By a mouse drag**: that bar with the app's own commands alone, when an
//!   area's app has any.
//! - **By a right click**: a menu that also has Undo, Redo and Delete, as a
//!   desktop's own fields have it, below the line pressed, above it when there
//!   is no room. What cannot be done now is greyed out, so each command keeps
//!   its place; text that is only read has Copy, Select all, Look up and
//!   Share… alone. The
//!   arrows, Home, End, Enter and Escape work it; a press outside only closes
//!   it; a shortcut (⌘C) closes it and runs.
//!
//! Neither takes focus, so the input keeps its own (what it does on blur does
//! not run, its selection shows) and a phone its keyboard, and a press in
//! them is outside no open layer: a dialog whose input they serve stays open.

use std::rc::Rc;

use gui::prelude::*;
use gui::{
    Dismiss, DismissPolicy, Div, Element, Icon, KeyEvent, Layer, NamedKey, Positioning, Side, SideAlign, Signal,
    TextMenu, deferred, div, icon,
};

use crate::dropdown_menu::{MenuItem, menu_box, menu_item_separator, menu_lit, menu_row_base, menu_shortcut};
use crate::motion::popper_in;
use crate::theme::{ColorRole, use_theme};

/// Between the bar and the selection.
const GAP: f32 = 8.0;
/// Between the menu and the line pressed.
const LINE_GAP: f32 = 2.0;
/// The menu's width: its longest command and shortcut, with room between.
const WIDTH: f32 = 208.0;

/// The menu's commands, in the groups its separators divide.
const GROUPS: [&[Command]; 4] = [
    &[Command::Undo, Command::Redo],
    &[Command::Cut, Command::Copy, Command::Paste, Command::Delete],
    &[Command::SelectAll],
    SERVICES,
];

/// What the system does with the text, where it does.
const SERVICES: &[Command] = if cfg!(any(target_os = "macos", target_os = "ios")) {
    &[Command::LookUp, Command::Share]
} else {
    &[]
};

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Command {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    /// The bar's alone: a right click selects the word itself.
    Select,
    SelectAll,
    LookUp,
    Share,
}

impl Command {
    fn label(self) -> &'static str {
        match self {
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Delete => "Delete",
            Self::Select => "Select",
            Self::SelectAll => "Select all",
            Self::LookUp => "Look up",
            Self::Share => "Share…",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Undo => Icon::Undo2,
            Self::Redo => Icon::Redo2,
            Self::Cut => Icon::Scissors,
            Self::Copy => Icon::Copy,
            Self::Paste => Icon::ClipboardPaste,
            Self::Delete => Icon::Trash2,
            Self::Select | Self::SelectAll => Icon::SquareDashedText,
            Self::LookUp => Icon::BookOpen,
            Self::Share => Icon::Share,
        }
    }

    /// The keys that do it in an input, as the platform writes them.
    fn keys(self) -> Option<&'static str> {
        let (apple, other) = match self {
            Self::Undo => ("⌘Z", "Ctrl+Z"),
            Self::Redo => ("⇧⌘Z", "Ctrl+Shift+Z"),
            Self::Cut => ("⌘X", "Ctrl+X"),
            Self::Copy => ("⌘C", "Ctrl+C"),
            Self::Paste => ("⌘V", "Ctrl+V"),
            Self::Delete | Self::Select | Self::LookUp | Self::Share => return None,
            Self::SelectAll => ("⌘A", "Ctrl+A"),
        };
        Some(if cfg!(any(target_os = "macos", target_os = "ios")) {
            apple
        } else {
            other
        })
    }

    /// Whether it changes the text, so text that is only read never has it.
    fn edits(self) -> bool {
        match self {
            Self::Undo | Self::Redo | Self::Cut | Self::Paste | Self::Delete => true,
            Self::Copy | Self::Select | Self::SelectAll | Self::LookUp | Self::Share => false,
        }
    }

    /// Whether `menu` can do it now.
    fn offered(self, menu: &TextMenu) -> bool {
        match self {
            Self::Undo => menu.can_undo(),
            Self::Redo => menu.can_redo(),
            Self::Cut => menu.has_selection() && menu.copyable() && menu.editable(),
            Self::Copy => menu.has_selection() && menu.copyable(),
            Self::Paste => menu.editable(),
            Self::Delete => menu.has_selection() && menu.editable(),
            Self::Select => menu.can_select(),
            Self::SelectAll => menu.can_select_all(),
            Self::LookUp | Self::Share => menu.has_services(),
        }
    }

    fn run(self, menu: &TextMenu) {
        match self {
            Self::Undo => menu.undo(),
            Self::Redo => menu.redo(),
            Self::Cut => menu.cut(),
            Self::Copy => menu.copy(),
            Self::Paste => menu.paste(),
            Self::Delete => menu.delete(),
            Self::Select => menu.select(),
            Self::SelectAll => menu.select_all(),
            Self::LookUp => menu.look_up(),
            Self::Share => menu.share(),
        }
    }
}

/// What the bar of `menu` offers, in a phone's order: nothing for a mouse,
/// which has the menu of a right click and the keys.
fn bar_commands(menu: &TextMenu) -> Vec<Command> {
    if menu.by_mouse() {
        return Vec::new();
    }
    [
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::Select,
        Command::SelectAll,
    ]
    .into_iter()
    .filter(|c| c.offered(menu))
    .collect()
}

/// A button of the bar.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum BarItem {
    Command(Command),
    /// The app's command of this label.
    Action(Rc<str>),
}

impl BarItem {
    fn label(&self) -> Rc<str> {
        match self {
            Self::Command(command) => command.label().into(),
            Self::Action(label) => Rc::clone(label),
        }
    }

    fn run(&self) {
        let label = match self {
            Self::Command(command) => return run(*command),
            Self::Action(label) => label,
        };
        gui::untrack(|| {
            if let Some(menu) = gui::text_menu()
                && let Some(action) = menu.actions().iter().find(|a| a.label() == label)
            {
                menu.act(action);
            }
        });
    }
}

/// What the system does with the text, on the bar of a touch over text that is
/// only read: an input's bar stays on one line.
fn bar_services(menu: &TextMenu) -> impl Iterator<Item = Command> {
    let has = !menu.by_mouse() && !menu.editable() && menu.has_services();
    SERVICES.iter().copied().filter(move |_| has)
}

/// What the bar of `menu` has: its commands, then the app's, then the
/// system's (tracked).
fn bar_items(menu: &TextMenu) -> Vec<BarItem> {
    let own = menu.actions();
    bar_commands(menu)
        .into_iter()
        .map(BarItem::Command)
        .chain(own.iter().map(|a| BarItem::Action(Rc::clone(a.label()))))
        .chain(bar_services(menu).map(BarItem::Command))
        .collect()
}

/// The groups of the menu of `menu`, those with no command for it left out.
fn menu_groups(menu: &TextMenu) -> Vec<Vec<Command>> {
    GROUPS
        .into_iter()
        .map(|group| {
            group
                .iter()
                .copied()
                .filter(|c| menu.editable() || !c.edits())
                .collect()
        })
        .filter(|group: &Vec<Command>| !group.is_empty())
        .collect()
}

/// The bar of a touch and the menu of a right click, each shown while the
/// window has a text menu it is for.
#[must_use]
pub fn text_menu_bar() -> Element {
    div()
        .pass_through()
        .position(Position::Absolute)
        .child(touch_bar())
        .child(pointer_menu())
        .into_element()
}

fn touch_bar() -> Element {
    let offered = || {
        gui::text_menu()
            .filter(|m| m.pointer().is_none())
            .map(|m| bar_items(&m))
            .unwrap_or_default()
    };
    gui::component::show(
        move || !offered().is_empty(),
        move || {
            let bounds = || gui::text_menu().map(|m| m.bounds()).unwrap_or_default();
            over_window(
                bounds,
                Side::Top,
                SideAlign::Center,
                GAP,
                bar().children([gui::component::each(offered, BarItem::clone, |item| button(item.key()))]),
            )
        },
    )
    .into_element()
}

/// `panel` in a layer over the window, on `side` of the box `anchor` in it.
fn over_window(
    anchor: impl Fn() -> gui::Bounds + Copy + 'static,
    side: Side,
    align: SideAlign,
    offset: f32,
    panel: Div,
) -> Element {
    let at = div()
        .pass_through()
        .position(Position::Absolute)
        .left(move || px(anchor().x))
        .top(move || px(anchor().y))
        .width(move || px(anchor().width))
        .height(move || px(anchor().height))
        .child(deferred(
            Positioning::Anchored {
                side,
                align,
                offset,
                match_width: false,
                fit_height: false,
            },
            panel,
        ));
    deferred(Positioning::Fill, div().size(pct(100.0)).pass_through().child(at)).into_element()
}

fn pointer_menu() -> Element {
    gui::component::show(
        || gui::text_menu().is_some_and(|m| m.pointer().is_some()),
        || {
            // One menu is for one value and one selection, so what it offers
            // stands as long as it does.
            let menu = gui::untrack(gui::text_menu);
            let at = menu.and_then(|m| m.pointer()).unwrap_or_default();
            let groups = menu.map_or_default(|m| menu_groups(&m));
            let offered: Vec<Command> =
                menu.map_or_default(|m| groups.iter().flatten().copied().filter(|c| c.offered(&m)).collect());
            let lit = Signal::new(None);
            div()
                .pass_through()
                .position(Position::Absolute)
                .child(deferred(Positioning::Fill, outside()))
                .child(over_window(
                    move || at,
                    Side::Bottom,
                    SideAlign::Start,
                    LINE_GAP,
                    panel(groups, offered, lit),
                ))
        },
    )
    .into_element()
}

/// The window behind the menu: a press there only closes it.
fn outside() -> Div {
    div()
        .size(pct(100.0))
        .focusable()
        .tab_stop(false)
        .focus_on_press(|_| false)
        .on_mouse_down(|_| close())
        .on_secondary_click(|_| close())
        .layer(Layer::new().branch().dismiss(DismissPolicy::NONE))
}

fn panel(groups: Vec<Vec<Command>>, offered: Vec<Command>, lit: Signal<Option<Command>>) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let mut panel = popper_in(
        menu_box(t)
            .named("text-menu")
            .width(WIDTH)
            .shadow(move || t.shadow(design.elevation().popup.shadow)),
        gui::style::Origin::CENTER,
    )
    .role(gui::Role::Menu)
    .focusable()
    .tab_stop(false)
    .focus_on_press(|_| false)
    // A press beside its rows is on the menu, not behind it.
    .on_mouse_down(|_| {})
    .on_secondary_click(|_| {});
    for (n, group) in groups.into_iter().enumerate() {
        if n > 0 {
            panel = panel.child(menu_item_separator(t));
        }
        for command in group {
            panel = panel.child(row(command, offered.contains(&command), lit));
        }
    }
    panel.layer(
        Layer::new()
            .branch()
            .dismiss(DismissPolicy::NONE)
            .on_key(move |ev| key(ev, &offered, lit)),
    )
}

fn row(command: Command, offered: bool, lit: Signal<Option<Command>>) -> Div {
    let t = use_theme();
    let item = MenuItem::default().disabled(!offered);
    menu_lit(menu_row_base(t, item), t, item, move || lit.get() == Some(command))
        .named("text-menu-item")
        .role(gui::Role::MenuItem)
        .focusable()
        .tab_stop(false)
        .focus_on_press(|_| false)
        .disabled(!offered)
        .on_hover(move |on| {
            if on {
                lit.set(Some(command));
            } else if gui::untrack(move || lit.get()) == Some(command) {
                lit.set(None);
            }
        })
        .child(
            icon(command.icon())
                .size(14.0)
                .text_color(move || t.color(ColorRole::MutedForeground)),
        )
        .child(command.label())
        .children(command.keys().map(|keys| menu_shortcut(t, keys)))
        .on_click(move |_| run(command))
}

fn run(command: Command) {
    if let Some(menu) = gui::untrack(gui::text_menu) {
        command.run(&menu);
    }
}

/// The keys of the open menu. A shortcut closes it and goes on to the input;
/// every other key is the menu's, as in a platform's own.
fn key(ev: &KeyEvent, offered: &[Command], lit: Signal<Option<Command>>) -> bool {
    let m = ev.modifiers;
    if m.command || m.control || m.alt {
        close();
        return false;
    }
    let now = gui::untrack(move || lit.get());
    let at = now.and_then(|c| offered.iter().position(|o| *o == c));
    if ev.is(NamedKey::Escape) {
        close();
    } else if ev.is(NamedKey::ArrowDown) {
        let next = at.map_or(0, |i| i.saturating_add(1));
        lit.set(offered.get(next).copied().or(now));
    } else if ev.is(NamedKey::ArrowUp) {
        let last = offered.len().saturating_sub(1);
        lit.set(offered.get(at.map_or(last, |i| i.saturating_sub(1))).copied());
    } else if ev.is(NamedKey::Home) {
        lit.set(offered.first().copied());
    } else if ev.is(NamedKey::End) {
        lit.set(offered.last().copied());
    } else if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) || ev.text.as_deref() == Some(" "))
        && let Some(command) = now
    {
        run(command);
    }
    true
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
        .flex_wrap(true)
        .align_items(Align::Center)
        .background(move || t.color(ColorRole::Popover))
        .text_color(move || t.color(ColorRole::PopoverForeground))
        .text_size(14.0)
        .line_height(20.0)
        // Its buttons touch, so it alone has corners and cuts theirs.
        .radius(11.0)
        .overflow(Overflow::Hidden)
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

fn button(item: BarItem) -> Element {
    let t = use_theme();
    div()
        .role(gui::Role::Button)
        .focusable()
        .tab_stop(false)
        .focus_on_press(|_| false)
        .cursor(gui::Cursor::Pointer)
        .padding_x(12.0)
        .padding_y(9.0)
        // A finger has no hover: its press shows by itself.
        .with_interaction(|d, i| d.background(move || (i.hovered() || i.pressed()).then(|| t.color(ColorRole::Accent))))
        .child(gui::text(&*item.label()))
        .on_click(move |_| item.run())
        .into_element()
}
