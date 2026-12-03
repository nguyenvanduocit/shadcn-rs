//! Agents pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod tool_call;

/// The built pages.
pub const PAGES: &[Page] = &[Page::new("tool-call", tool_call::render, tool_call::script)];
