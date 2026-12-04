//! Playground pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div};

use super::Page;

pub mod api_key_input;
pub mod eval_results;
pub mod generation_stats;
pub mod model_parameters;
pub mod prompt_template;
pub mod response_compare;
pub mod retrieved_chunks;
pub mod system_prompt_editor;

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
    Page::new("eval-results", eval_results::render, eval_results::script),
    Page::new("retrieved-chunks", retrieved_chunks::render, retrieved_chunks::script),
    Page::new("generation-stats", generation_stats::render, generation_stats::script),
    Page::new("response-compare", response_compare::render, response_compare::script),
    Page::new("api-key-input", api_key_input::render, api_key_input::script),
    Page::new("model-parameters", model_parameters::render, model_parameters::script),
    Page::new(
        "system-prompt-editor",
        system_prompt_editor::render,
        system_prompt_editor::script,
    ),
    Page::new("prompt-template", prompt_template::render, prompt_template::script),
];
