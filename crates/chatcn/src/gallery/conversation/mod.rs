//! Conversation pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div};

use super::Page;

pub mod branch_navigator;
pub mod checkpoint;
pub mod compaction_marker;
#[expect(clippy::module_inception, reason = "the element is named as its category")]
pub mod conversation;
pub mod empty_state;
pub mod long_message_collapse;
pub mod message;
pub mod message_actions;
pub mod message_edit;
pub mod message_error;
pub mod message_feedback;
pub mod message_parts;
pub mod open_in_chat;
pub mod retry_with_model;
pub mod scroll_to_bottom;
pub mod sources_first_answer;
pub mod streaming_caret;
pub mod suggestions;
pub mod system_notice;
pub mod thinking_indicator;

/// A column of examples' parts.
pub(crate) fn stack(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("conversation", conversation::render, conversation::script),
    Page::new("message", message::render, message::script),
    Page::new("message-parts", message_parts::render, message_parts::script),
    Page::new("message-actions", message_actions::render, message_actions::script),
    Page::new("message-feedback", message_feedback::render, message_feedback::script),
    Page::new("message-edit", message_edit::render, message_edit::script),
    Page::new("branch-navigator", branch_navigator::render, branch_navigator::script),
    Page::new("message-error", message_error::render, message_error::script),
    Page::new("scroll-to-bottom", scroll_to_bottom::render, scroll_to_bottom::script),
    Page::new(
        "thinking-indicator",
        thinking_indicator::render,
        thinking_indicator::script,
    ),
    Page::new("streaming-caret", streaming_caret::render, streaming_caret::script),
    Page::new("system-notice", system_notice::render, system_notice::script),
    Page::new("checkpoint", checkpoint::render, checkpoint::script),
    Page::new("empty-state", empty_state::render, empty_state::script),
    Page::new("suggestions", suggestions::render, suggestions::script),
    Page::new("open-in-chat", open_in_chat::render, open_in_chat::script),
    Page::new(
        "long-message-collapse",
        long_message_collapse::render,
        long_message_collapse::script,
    ),
    Page::new(
        "sources-first-answer",
        sources_first_answer::render,
        sources_first_answer::script,
    ),
    Page::new("retry-with-model", retry_with_model::render, retry_with_model::script),
    Page::new(
        "compaction-marker",
        compaction_marker::render,
        compaction_marker::script,
    ),
];
