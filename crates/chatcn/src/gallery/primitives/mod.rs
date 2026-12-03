//! Primitives pages: chatcn's Menu, Popover and Dialog. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod dialog;
pub mod menu;
pub mod popover;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("menu", menu::render, menu::script),
    Page::new("popover", popover::render, popover::script),
    Page::new("dialog", dialog::render, dialog::script),
];
