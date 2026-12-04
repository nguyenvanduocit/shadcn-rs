//! Workspace pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div};

use super::Page;

pub mod ai_sdk;
pub mod artifact;
pub mod artifact_panel;
pub mod artifact_versions;
pub mod jsx_preview;
pub mod resizable;
pub mod web_preview;

/// A column with `gap` between its children.
pub(crate) fn stack(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

/// A label over its example.
pub(crate) fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .min_width(0.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("resizable", resizable::render, resizable::script),
    Page::new("artifact", artifact::render, artifact::script),
    Page::new("artifact-panel", artifact_panel::render, artifact_panel::script),
    Page::new(
        "artifact-versions",
        artifact_versions::render,
        artifact_versions::script,
    ),
    Page::new("web-preview", web_preview::render, web_preview::script),
    Page::new("jsx-preview", jsx_preview::render, jsx_preview::script),
    Page::new("ai-sdk", ai_sdk::render, ai_sdk::script),
];
