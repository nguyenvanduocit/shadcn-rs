//! Composer pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod send_button;

/// The built pages.
pub const PAGES: &[Page] = &[Page::new("send-button", send_button::render, send_button::script)];
