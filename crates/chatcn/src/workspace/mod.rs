//! Workspace: the elements of chatcn's Workspace category. Callers write `chatcn::workspace::artifact(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).
#![warn(missing_docs)]

pub mod glyphs;
pub(crate) mod parts;

mod ai_sdk;
mod artifact;
mod artifact_panel;
mod artifact_versions;
mod jsx_preview;
mod resizable;
mod web_preview;

pub use ai_sdk::{
    ChatRequest, ChatSink, ChatTransport, ChatTrigger, ChatcnActions, ChatcnChat, MockScripts, MockTurn,
    mock_transport, use_chatcn_chat,
};
pub use jsx_preview::{
    JsxError, JsxExpr, JsxNode, JsxPreview, JsxPreviewLabels, JsxProps, JsxValue, MAX_DEPTH, UnknownComponent,
    extract_jsx, jsx_preview, parse_jsx, safe_image, safe_link,
};

pub use artifact::{Artifact, ArtifactKind, ArtifactLabels, ArtifactStatus, artifact};
pub(crate) use artifact::{PANEL, map_box, map_rows, minimap, status_glyph};
pub use artifact_panel::{
    ArtifactLayout, ArtifactLayoutMode, ArtifactPanel, ArtifactPanelLabels, ArtifactSource, ArtifactView, SHEET_BELOW,
    artifact_layout, artifact_panel, artifact_panel_action, download_name,
};
pub use artifact_versions::{
    ArtifactVersion, ArtifactVersions, ArtifactVersionsLabels, ArtifactVersionsVariant, LineDiff, REFRESH,
    artifact_versions, diff_lines, format_relative,
};
pub(crate) use artifact_versions::{StepperNames, diff_stat, stepper};
pub use resizable::{
    ResizableGroup, ResizableHandle, ResizableMemory, ResizablePanel, ResizablePanelHandle, ResizableStorage, Size,
    resizable_group, resizable_handle, resizable_panel,
};
pub use web_preview::{
    WebPage, WebPreview, WebPreviewDevice, WebPreviewError, WebPreviewLabels, WebPreviewLog, WebPreviewLogLevel,
    display_url, normalize_url, web_preview,
};
