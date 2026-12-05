//! Knowledge pages. One `pub mod` and one `PAGES` line per element.

use crate::gallery::Page;

// Search and grounding.
pub mod embedding_map;
pub mod entity_card;
pub mod grounding_meter;
pub mod hybrid_search_box;
pub mod query_rewrite;
pub mod retrieval_debugger;
pub mod unsupported_claim;

// Ingestion and corpus.
pub mod chunk_inspector;
pub mod chunking_config;
pub mod corpus_manager;
pub mod crawl_progress;
pub mod file_library;
pub mod ingestion_pipeline;
pub mod source_sync_grid;

// Notebooks, graphs and documents.
pub mod cited_span_pdf;
pub mod knowledge_graph;
pub mod mind_map;
pub mod notebook_sources;
pub mod pdf_viewer;
pub mod study_tools;

/// The built pages.
pub const PAGES: &[Page] = &[
    // Search and grounding.
    Page::new(
        "hybrid-search-box",
        hybrid_search_box::render,
        hybrid_search_box::script,
    ),
    Page::new(
        "unsupported-claim",
        unsupported_claim::render,
        unsupported_claim::script,
    ),
    Page::new("grounding-meter", grounding_meter::render, grounding_meter::script),
    Page::new("query-rewrite", query_rewrite::render, query_rewrite::script),
    Page::new("entity-card", entity_card::render, entity_card::script),
    Page::new("embedding-map", embedding_map::render, embedding_map::script),
    Page::new(
        "retrieval-debugger",
        retrieval_debugger::render,
        retrieval_debugger::script,
    ),
    // Ingestion and corpus.
    Page::new("source-sync-grid", source_sync_grid::render, source_sync_grid::script),
    Page::new("crawl-progress", crawl_progress::render, crawl_progress::script),
    Page::new("corpus-manager", corpus_manager::render, corpus_manager::script),
    Page::new(
        "ingestion-pipeline",
        ingestion_pipeline::render,
        ingestion_pipeline::script,
    ),
    Page::new("file-library", file_library::render, file_library::script),
    Page::new("chunk-inspector", chunk_inspector::render, chunk_inspector::script),
    Page::new("chunking-config", chunking_config::render, chunking_config::script),
    // Notebooks, graphs and documents.
    Page::new("notebook-sources", notebook_sources::render, notebook_sources::script),
    Page::new("study-tools", study_tools::render, study_tools::script),
    Page::new("knowledge-graph", knowledge_graph::render, knowledge_graph::script),
    Page::new("mind-map", mind_map::render, mind_map::script),
    Page::new("pdf-viewer", pdf_viewer::render, pdf_viewer::script),
    Page::new("cited-span-pdf", cited_span_pdf::render, cited_span_pdf::script),
];
