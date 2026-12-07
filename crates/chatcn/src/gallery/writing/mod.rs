//! Writing pages. One `pub mod` and one `PAGES` line per element.

use crate::gallery::Page;

pub mod deck_generator;
pub mod doc_chat_split;
pub mod enhanced_notes;
pub mod meeting_summary;
pub mod side_by_side_translate;
pub mod suggest_changes;
pub mod summary_length;
pub mod tone_controls;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("summary-length", summary_length::render, summary_length::script),
    Page::new("tone-controls", tone_controls::render, tone_controls::script),
    Page::new(
        "side-by-side-translate",
        side_by_side_translate::render,
        side_by_side_translate::script,
    ),
    Page::new("meeting-summary", meeting_summary::render, meeting_summary::script),
    Page::new("suggest-changes", suggest_changes::render, suggest_changes::script),
    Page::new("enhanced-notes", enhanced_notes::render, enhanced_notes::script),
    Page::new("doc-chat-split", doc_chat_split::render, doc_chat_split::script),
    Page::new("deck-generator", deck_generator::render, deck_generator::script),
];
