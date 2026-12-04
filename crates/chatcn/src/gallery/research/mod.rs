//! Research pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod canvas;
pub mod document_viewer;
pub mod inline_suggestion;
pub mod research_progress;
pub mod research_report;
pub mod search_results;
pub mod selection_toolbar;
pub mod source_document;

/// The Research pages, in the docs' order.
pub const PAGES: &[Page] = &[
    Page::new(
        "research-progress",
        research_progress::render,
        research_progress::script,
    ),
    Page::new("research-report", research_report::render, research_report::script),
    Page::new("search-results", search_results::render, search_results::script),
    Page::new("source-document", source_document::render, source_document::script),
    Page::new("document-viewer", document_viewer::render, document_viewer::script),
    Page::new("canvas", canvas::render, canvas::script),
    Page::new(
        "selection-toolbar",
        selection_toolbar::render,
        selection_toolbar::script,
    ),
    Page::new(
        "inline-suggestion",
        inline_suggestion::render,
        inline_suggestion::script,
    ),
];
