//! The command palette (⌘K): a command list in a dialog. Its commands go to
//! a page or run an action; each raises a toast.

use std::sync::Arc;

use gui::prelude::*;
use gui::{Div, Element, Icon, icon, text};
use shadcn::{CommandItem, CommandSection, command, command_input, command_list, dialog, theme, toast};

use crate::shell::{Nav, Route};

/// The palette's actions, beside the pages.
const ACTIONS: [&str; 2] = ["Show a toast", "Sign out"];

pub fn palette(nav: Nav) -> Element {
    let pages: Vec<CommandItem> = Route::ALL
        .iter()
        .map(|r| CommandItem::new(format!("Go to {}", r.title())))
        .collect();
    let sections = Arc::new(vec![
        CommandSection::group(Some("Pages"), pages),
        CommandSection::Separator,
        CommandSection::group(Some("Actions"), ACTIONS.map(CommandItem::new)),
        CommandSection::empty("No results found."),
    ]);
    let on_select = move |item: CommandItem| {
        let to = Route::ALL
            .into_iter()
            .find(|r| item.value == format!("Go to {}", r.title()));
        match to {
            Some(route) => {
                nav.go(route);
                toast(format!("Opened {}", route.title()));
            }
            None if item.value == "Sign out" => {
                toast("Signed out");
            }
            None => {
                toast::success("Hello from the command palette");
            }
        }
        nav.palette.set(false);
    };
    let row = |item: &CommandItem, row: Div| {
        let glyph = if item.value.starts_with("Go to") {
            Icon::FileText
        } else {
            Icon::Sparkles
        };
        row.child(icon(glyph).text_color(theme().muted_foreground))
            .child(text(item.value.clone()))
    };
    dialog("Command palette", |p| {
        p.hidden_header()
            .description("Go to a page or run an action.")
            .named("palette")
            .padding(0.0)
            .gap(0.0)
            .max_width(560.0)
            .overflow(Overflow::Hidden)
            .child(
                command()
                    .child(command_input("Type a command or search..."))
                    .child(command_list(sections, row).on_select(on_select).max_h_px(320.0)),
            )
    })
    .open(nav.palette)
    .into_element()
}
