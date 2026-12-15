//! The gallery pages (D181): one page per built element, gui types only, so the gallery shell
//! (`examples/gallery`) and later the docs crate mount them with no rework.
//!
//! A page is `src/gallery/<category>/<element>.rs` with `pub fn render() -> gui::Element` (the page, building its
//! own state; the shell has installed the shadcn and chatcn themes around it) and
//! `pub fn script(&mut gui::Scenario) -> Result<(), gui::ScenarioError>` (drives it and takes frames). A batch
//! registers it with one line in its category's `PAGES`, so batches never touch the same line.
//!
//! [`entries`] lists every element chatcn documents, built or planned, by category: the foundation's
//! [`FOUNDATION`] and the batches' [`ELEMENTS`].

pub mod agents;
pub mod app_builder;
pub mod apps_sdk;
pub mod billing;
pub mod blocks;
pub mod chat_layouts;
pub mod code;
pub mod collaboration;
pub mod commerce;
pub mod composer;
pub mod computer_use;
pub mod content;
pub mod conversation;
pub mod data;
pub mod evals;
pub mod generative_ui;
pub mod knowledge;
pub mod marketing;
pub mod observability;
pub mod planning;
pub mod playground;
pub mod primitives;
pub mod research;
pub mod runs;
pub mod safety;
pub mod settings;
pub mod shell;
pub mod voice;
pub mod workspace;
pub mod writing;

use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div, text};

use crate::theme::use_chatcn;

/// A gallery page.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// The element's name, as chatcn names it (`send-button`).
    pub name: &'static str,
    /// Build the page.
    pub render: fn() -> Element,
    /// Drive the page and take frames.
    pub script: fn(&mut Scenario) -> Result<(), ScenarioError>,
}

impl Page {
    /// A page: `Page::new("send-button", send_button::render, send_button::script)`.
    #[must_use]
    pub const fn new(
        name: &'static str,
        render: fn() -> Element,
        script: fn(&mut Scenario) -> Result<(), ScenarioError>,
    ) -> Self {
        Self { name, render, script }
    }
}

/// A category: its title as chatcn writes it and its built pages.
#[derive(Clone, Copy, Debug)]
pub struct Category {
    /// The title (`Composer`), as in [`ELEMENTS`] without a batch number.
    pub title: &'static str,
    /// The built pages, in the order a batch added them.
    pub pages: &'static [Page],
}

/// Every category with built pages. A category not here yet is added with its first page.
pub const PAGES: &[Category] = &[
    Category {
        title: "Primitives",
        pages: primitives::PAGES,
    },
    Category {
        title: "Conversation",
        pages: conversation::PAGES,
    },
    Category {
        title: "Composer",
        pages: composer::PAGES,
    },
    Category {
        title: "Agents",
        pages: agents::PAGES,
    },
    Category {
        title: "Content",
        pages: content::PAGES,
    },
    Category {
        title: "Planning",
        pages: planning::PAGES,
    },
    Category {
        title: "Runs",
        pages: runs::PAGES,
    },
    Category {
        title: "Code",
        pages: code::PAGES,
    },
    Category {
        title: "Research",
        pages: research::PAGES,
    },
    Category {
        title: "Workspace",
        pages: workspace::PAGES,
    },
    Category {
        title: "Generative UI",
        pages: generative_ui::PAGES,
    },
    Category {
        title: "Playground",
        pages: playground::PAGES,
    },
    Category {
        title: "Chat layouts",
        pages: chat_layouts::PAGES,
    },
    Category {
        title: "Data",
        pages: data::PAGES,
    },
    Category {
        title: "Observability",
        pages: observability::PAGES,
    },
    Category {
        title: "Evals",
        pages: evals::PAGES,
    },
    Category {
        title: "Knowledge",
        pages: knowledge::PAGES,
    },
    Category {
        title: "Computer use",
        pages: computer_use::PAGES,
    },
    Category {
        title: "App builder",
        pages: app_builder::PAGES,
    },
    Category {
        title: "Writing",
        pages: writing::PAGES,
    },
    Category {
        title: "Safety",
        pages: safety::PAGES,
    },
    Category {
        title: "Commerce",
        pages: commerce::PAGES,
    },
    Category {
        title: "Settings",
        pages: settings::PAGES,
    },
    Category {
        title: "Shell",
        pages: shell::PAGES,
    },
    Category {
        title: "Voice",
        pages: voice::PAGES,
    },
    Category {
        title: "Collaboration",
        pages: collaboration::PAGES,
    },
    Category {
        title: "Billing",
        pages: billing::PAGES,
    },
    Category {
        title: "Marketing",
        pages: marketing::PAGES,
    },
    Category {
        title: "Apps SDK",
        pages: apps_sdk::PAGES,
    },
    Category {
        title: "Blocks",
        pages: blocks::PAGES,
    },
];

/// Every built page, with its category's title.
pub fn pages() -> impl Iterator<Item = (&'static str, &'static Page)> {
    PAGES.iter().flat_map(|c| c.pages.iter().map(move |p| (c.title, p)))
}

/// The built page named `name`.
#[must_use]
pub fn page(name: &str) -> Option<&'static Page> {
    pages().map(|(_, p)| p).find(|p| p.name == name)
}

/// The element inventory: `batch, category, name, tier` per line, the plan's own list
/// (`docs/m10/chatcn-batches.tsv`, one source for the plan and the gallery).
pub const ELEMENTS: &str = include_str!("../../../../docs/m10/chatcn-batches.tsv");

/// One documented element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its category's title, without the batch's number (`Agents`, not `Agents 2`).
    pub category: &'static str,
    /// Its name (`tool-call`).
    pub name: &'static str,
    /// `free` or `pro`.
    pub tier: &'static str,
}

/// The elements the foundation builds (CHATCN-F), which no batch carries, so [`ELEMENTS`] does not list them:
/// chatcn's Primitives.
pub const FOUNDATION: &[Entry] = &[
    Entry {
        category: "Primitives",
        name: "menu",
        tier: "free",
    },
    Entry {
        category: "Primitives",
        name: "popover",
        tier: "free",
    },
    Entry {
        category: "Primitives",
        name: "dialog",
        tier: "free",
    },
];

/// Every documented element: the foundation's, then the batches' in inventory order.
pub fn entries() -> impl Iterator<Item = Entry> {
    FOUNDATION
        .iter()
        .copied()
        .chain(ELEMENTS.lines().skip(1).filter_map(|line| {
            let mut cols = line.split('\t').skip(1);
            let (category, name, tier) = (cols.next()?, cols.next()?, cols.next()?);
            let category = category.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
            Some(Entry { category, name, tier })
        }))
}

/// A page's frame: its title, the lead under it, then the examples.
pub fn page_frame(title: &'static str, lead: &'static str, examples: impl IntoIterator<Item = Div>) -> Div {
    let c = use_chatcn();
    div()
        .named("gallery-page")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(24.0)
        .padding(32.0)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(text(title).text_size(24.0).font_weight(600))
                .child(text(lead).text_size(14.0).text_color(move || c.get().fg_muted)),
        )
        .children(examples)
}

/// One example on a page: its caption over a framed preview.
pub fn example(caption: &'static str, preview: impl IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .named("gallery-example")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            text(caption)
                .text_size(13.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .named("gallery-preview")
                .padding(24.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().bg)
                .child(preview),
        )
}

/// The centre of the first node named `name` in the last frame.
pub fn center_of(s: &Scenario, name: &str) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .walk()
        .find(|n| n.name == Some(name))
        .map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            (b.x + b.width / 2.0, b.y + b.height / 2.0)
        })
        .ok_or_else(|| ScenarioError::TextNotFound(format!("a node named {name}")))
}

/// Click the first node named `name`, and let the frame settle.
pub fn click_named(s: &mut Scenario, name: &str) -> Result<(), ScenarioError> {
    let (x, y) = center_of(s, name)?;
    s.click(x, y);
    s.settle()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inventory_lists_every_element_once_and_every_page_is_in_it() {
        let all: Vec<Entry> = entries().collect();
        assert_eq!(
            all.len(),
            847,
            "every element chatcn documents, the primitives included"
        );
        for name in ["menu", "popover", "dialog"] {
            assert!(
                all.iter().any(|e| e.name == name && e.category == "Primitives"),
                "{name} is listed under Primitives"
            );
            assert!(page(name).is_some(), "{name} has a built page");
        }
        let mut names: Vec<&str> = all.iter().map(|e| e.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len(), "names are unique");
        for (category, page) in pages() {
            assert!(
                all.iter().any(|e| e.name == page.name && e.category == category),
                "{} is in the inventory under {category}",
                page.name
            );
        }
    }
}
