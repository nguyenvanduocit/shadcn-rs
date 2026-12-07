//! Safety pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div, text};

use super::Page;
use crate::theme::use_chatcn;

/// Labelled access with revoke.
pub mod access_scope;
/// AI labels and who wrote what.
pub mod ai_label;
/// A photo and a note behind a cover.
pub mod content_gate;
/// Personal details found in a draft.
pub mod pii_chip;
/// A refusal with the closest safe route.
pub mod refusal_message;
/// Reporting a made up citation.
pub mod report_dialog;
/// A payment plan with each step rated.
pub mod risk_badge;
/// Three agents stopped from one header.
pub mod stop_all;
/// Archived newsletters with time to undo.
pub mod undo_window;
/// Two actions and their reasons.
pub mod why_card;

/// A label over its example.
pub(crate) fn labelled(label: &'static str, body: impl gui::IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .min_width(0.0)
        .child(
            text(label)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted),
        )
        .child(body)
}

/// Two columns of labelled states.
pub(crate) fn grid() -> Div {
    div()
        .display(Display::Grid)
        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
        .gap(24.0)
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("why-card", why_card::render, why_card::script),
    Page::new("stop-all", stop_all::render, stop_all::script),
    Page::new("undo-window", undo_window::render, undo_window::script),
    Page::new("access-scope", access_scope::render, access_scope::script),
    Page::new("pii-chip", pii_chip::render, pii_chip::script),
    Page::new("refusal-message", refusal_message::render, refusal_message::script),
    Page::new("ai-label", ai_label::render, ai_label::script),
    Page::new("content-gate", content_gate::render, content_gate::script),
    Page::new("report-dialog", report_dialog::render, report_dialog::script),
    Page::new("risk-badge", risk_badge::render, risk_badge::script),
];
