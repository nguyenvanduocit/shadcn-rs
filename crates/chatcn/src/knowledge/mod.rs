//! Knowledge: the elements of chatcn's Knowledge category, laid out as [`crate::composer`] is: search and
//! grounding over a corpus, ingesting and chunking it, and notebooks, graphs and documents built on it. Callers
//! write `chatcn::knowledge::hybrid_search_box(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

#[macro_use]
mod glyphs;

// Search and grounding: hybrid search box, query rewrite, retrieval debugger, grounding meter, unsupported claim,
// entity card, embedding map.
mod search_parts;

mod embedding_map;
pub use embedding_map::{
    EmbeddingCluster, EmbeddingMap, EmbeddingMapProps, EmbeddingNeighbor, EmbeddingPoint, EmbeddingQuery, embedding_map,
};

mod entity_card;
pub use entity_card::{
    EntityCard, EntityCardData, EntityCardLabels, EntityCardProps, EntityCardStatus, EntityDocument, EntityPeriod,
    EntityRelated, entity_card,
};

mod grounding_meter;
pub use grounding_meter::{
    GroundedSentence, GroundedText, GroundingMeter, GroundingMeterLabels, GroundingMeterProps, GroundingSupport,
    GroundingVariant, grounded_text, grounding_meter, grounding_share,
};

mod hybrid_search_box;
pub use hybrid_search_box::{
    HybridFilter, HybridMode, HybridRanked, HybridResult, HybridSearchBox, HybridSearchBoxLabels, HybridSearchBoxProps,
    HybridStatus, hybrid_rank, hybrid_search_box, hybrid_shares,
};

mod query_rewrite;
pub use query_rewrite::{QueryRewrite, QueryRewriteProps, SubQuery, SubQueryStatus, query_rewrite};

mod retrieval_debugger;
pub use retrieval_debugger::{
    RetrievalCandidate, RetrievalDebugger, RetrievalDebuggerProps, RetrievalStage, RetrievalTimings, RetrievalVariant,
    RetrievalVariantKind, retrieval_debugger, retrieval_movement, retrieval_reranked,
};

mod unsupported_claim;
pub use unsupported_claim::{UnsupportedClaim, UnsupportedClaimProps, unsupported_claim};

// Ingestion and corpus: crawl progress, file library, corpus manager, source sync grid, ingestion pipeline, chunk
// inspector, chunking config.
mod ingest_parts;

mod corpus_manager;
pub use corpus_manager::{
    CorpusAccessLevel, CorpusCollection, CorpusGrant, CorpusGroup, CorpusIndexState, CorpusManager,
    CorpusManagerLabels, CorpusManagerProps, corpus_manager,
};

mod chunk_inspector;
pub use chunk_inspector::{
    Chunk, ChunkDocument, ChunkInspector, ChunkInspectorProps, ChunkNeighbor, ChunkTone, chunk_inspector,
};

mod chunking_config;
pub use chunking_config::{
    ChunkingConfig, ChunkingConfigProps, ChunkingSample, ChunkingSizeRange, ChunkingStrategy, ChunkingStrategyOption,
    ChunkingValue, chunk_text, chunking_config,
};

mod file_library;
pub use file_library::{
    FileLibrary, FileLibraryProps, LibraryAction, LibraryFile, LibraryFileState, LibraryView, file_library,
};

mod ingestion_pipeline;
pub use ingestion_pipeline::{
    IngestionFile, IngestionPipeline, IngestionPipelineLabels, IngestionPipelineProps, IngestionStage, IngestionStatus,
    ingestion_pipeline,
};

mod crawl_progress;
pub use crawl_progress::{
    CrawlPage, CrawlPageState, CrawlProgress, CrawlProgressLabels, CrawlProgressProps, CrawlStatus, crawl_progress,
};

mod source_sync_grid;
pub use source_sync_grid::{SourceSyncGrid, SourceSyncGridProps, SyncSource, SyncState, source_sync_grid};

// Notebooks, graphs and documents: study tools, notebook sources, knowledge graph, mind map, pdf viewer, cited
// span pdf.
mod notebook_parts;

mod cited_span_pdf;
pub use cited_span_pdf::{CitedSentence, CitedSpanPdf, CitedSpanPdfLabels, CitedSpanPdfProps, cited_span_pdf};

mod notebook_sources;
pub use notebook_sources::{
    NotebookSource, NotebookSourceKind, NotebookSourceStatus, NotebookSources, NotebookSourcesProps,
    notebook_answering, notebook_sources,
};

mod knowledge_graph;
pub use knowledge_graph::{
    GraphEntity, GraphPoint, GraphRelation, KnowledgeGraph, KnowledgeGraphProps, knowledge_graph,
    knowledge_graph_layout, knowledge_graph_lit,
};

mod mind_map;
pub use mind_map::{MindMap, MindMapNode, MindMapPlaced, MindMapProps, mind_map, mind_map_layout};

mod pdf_viewer;
pub use pdf_viewer::{
    PdfBlock, PdfBlockKind, PdfDocument, PdfHighlight, PdfMatch, PdfPage, PdfPageImage, PdfRect, PdfSpan, PdfViewer,
    PdfViewerProps, PdfZoom, pdf_find, pdf_find_all, pdf_viewer,
};

mod study_tools;
pub use study_tools::{
    Flashcard, GuidePoint, GuideSection, QuizQuestion, StudyGrade, StudySource, StudyStatus, StudyTab, StudyTools,
    StudyToolsLabels, StudyToolsProps, study_tools,
};
