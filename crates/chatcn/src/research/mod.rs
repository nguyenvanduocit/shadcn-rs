//! Research: a deep research run and its report, search results, document sources and their viewer, a writing
//! canvas with suggested edits, the selection toolbar and inline ghost-text suggestions. Callers write
//! `chatcn::research::research_progress(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

pub(crate) mod glyphs;
mod parts;

mod canvas;
mod document_viewer;
mod inline_suggestion;
pub(crate) mod research_progress;
mod research_report;
mod search_results;
pub(crate) mod selection_toolbar;
mod source_document;

pub use canvas::{
    CanvasBlock, CanvasBlockKind, CanvasDoc, CanvasPoint, CanvasProps, CanvasSelection, CanvasSuggestion,
    CanvasSuggestionStatus, CanvasVersion, canvas, use_canvas_suggestions,
};
pub use document_viewer::{
    DocumentHighlight, DocumentPage, DocumentSource, DocumentViewer, DocumentViewerProps, document_from_part,
    document_viewer,
};
pub use inline_suggestion::{InlineSuggestion, InlineSuggestionProps, ghost_after, inline_suggestion};
pub use research_progress::{
    ResearchActivity, ResearchActivityKind, ResearchCurrent, ResearchPhase, ResearchPlanStep, ResearchProgressProps,
    ResearchStatus, ResearchStepStatus, research_progress,
};
pub use research_report::{
    ReportBlock, ReportDensity, ReportSection, ReportSource, ResearchReportProps, report_slug, research_report,
    research_report_to_markdown,
};
pub use search_results::{
    SearchDate, SearchResult, SearchResults, SearchResultsProps, SearchResultsVariant, format_search_count,
    search_results,
};
pub use selection_toolbar::{
    ASK, COPY, SelectionInfo, SelectionToolbar, SelectionToolbarAction, SelectionToolbarProps, selection_toolbar,
};
pub use source_document::{
    SourceDocument, SourceDocumentProps, SourceDocumentVariant, SourceDocumentViewer, source_document,
};
