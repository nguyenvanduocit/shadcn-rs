//! Content pages. One `pub mod` and one `PAGES` line per element.

use gui::image::ImageSource;
use gui::{Scenario, ScenarioError};

use super::Page;

pub mod ansi_output;
pub mod code_block;
pub mod file_card;
pub mod image;
pub mod image_grid;
pub mod inline_code;
pub mod json_viewer;
pub mod link_preview;
pub mod markdown;
pub mod math;
pub mod mermaid;
pub mod snippet;
pub mod streaming_text;
pub mod table;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("markdown", markdown::render, markdown::script),
    Page::new("streaming-text", streaming_text::render, streaming_text::script),
    Page::new("code-block", code_block::render, still),
    Page::new("inline-code", inline_code::render, still),
    Page::new("table", table::render, still),
    Page::new("math", math::render, still),
    Page::new("mermaid", mermaid::render, still),
    Page::new("image", image::render, still),
    Page::new("image-grid", image_grid::render, still),
    Page::new("file-card", file_card::render, still),
    Page::new("link-preview", link_preview::render, still),
    Page::new("json-viewer", json_viewer::render, still),
    Page::new("ansi-output", ansi_output::render, ansi_output::script),
    Page::new("snippet", snippet::render, still),
];

/// One frame of a page that does not move.
pub fn still(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("default")?;
    Ok(())
}

/// A `w`×`h` picture: a soft diagonal gradient from `from` to `to` (RGB), standing in for a photo.
#[must_use]
pub fn picture(w: u32, h: u32, from: [u8; 3], to: [u8; 3]) -> Option<ImageSource> {
    let mut rgba = Vec::new();
    let span = w.saturating_add(h).max(1);
    for y in 0..h {
        for x in 0..w {
            let t = x.saturating_add(y).min(span);
            for (a, b) in from.iter().zip(to) {
                let mixed = u32::from(*a)
                    .saturating_mul(span.saturating_sub(t))
                    .saturating_add(u32::from(b).saturating_mul(t))
                    .checked_div(span)
                    .unwrap_or(0);
                rgba.push(u8::try_from(mixed).unwrap_or(u8::MAX));
            }
            rgba.push(255);
        }
    }
    ImageSource::from_rgba(w, h, &rgba)
}
