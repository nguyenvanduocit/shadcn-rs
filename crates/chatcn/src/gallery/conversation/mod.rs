//! Conversation pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod thinking_indicator;

/// The built pages.
pub const PAGES: &[Page] = &[Page::new(
    "thinking-indicator",
    thinking_indicator::render,
    thinking_indicator::script,
)];
