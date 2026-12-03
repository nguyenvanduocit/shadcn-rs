//! Agents: the elements of chatcn's Agents category. Callers write `chatcn::agents::tool_call(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod glyphs;
mod parts;

mod renderers;

mod citation;
mod reasoning;
mod run_status;
mod sources;
mod step_timer;
mod tool_bash;
mod tool_call;
mod tool_code_exec;
mod tool_file_edit;
mod tool_file_read;
mod tool_file_write;
mod tool_search_code;
mod tool_web_fetch;
mod tool_web_search;
mod trace;
mod trace_group;

pub use citation::{CITATION_OPEN_DELAY, Citation, CitationProps, CitationSource, CitationVariant, citation};
pub use parts::format_step_duration;
pub use reasoning::{Reasoning, ReasoningProps, ReasoningState, ReasoningVariant, reasoning};
pub use renderers::{ToolRenderer, ToolRenderers, ToolSource, render_tool_part};
pub use run_status::{RunState, RunStatusProps, RunStatusVariant, run_status};
pub use sources::{Source, Sources, SourcesProps, sources, sources_from_parts};
pub use step_timer::{StepTimerProps, step_timer};
pub use tool_bash::{TOOL_BASH_NAMES, ToolBash, ToolBashProps, tool_bash, tool_bash_part, tool_bash_renderers};
pub use tool_call::{ToolCall, ToolCallProps, ToolCallVariant, tool_call};
pub use tool_code_exec::{
    TOOL_CODE_EXEC_NAMES, ToolCodeExec, ToolCodeExecProps, tool_code_exec, tool_code_exec_part,
    tool_code_exec_renderers,
};
pub use tool_file_edit::{
    DiffKind, DiffLine, TOOL_FILE_EDIT_NAMES, ToolFileEdit, ToolFileEditProps, diff_lines, parse_unified_diff,
    tool_file_edit, tool_file_edit_part, tool_file_edit_renderers,
};
pub use tool_file_read::{
    TOOL_FILE_READ_NAMES, ToolCodePreviewProps, ToolFileRead, ToolFileReadProps, tool_code_preview, tool_file_read,
    tool_file_read_part, tool_file_read_renderers,
};
pub use tool_file_write::{
    TOOL_FILE_WRITE_NAMES, ToolFileWrite, ToolFileWriteProps, tool_file_write, tool_file_write_part,
    tool_file_write_renderers,
};
pub use tool_search_code::{
    CodeMatch, TOOL_SEARCH_CODE_NAMES, ToolSearchCode, ToolSearchCodeProps, tool_search_code, tool_search_code_part,
    tool_search_code_renderers,
};
pub use tool_web_fetch::{
    TOOL_WEB_FETCH_NAMES, ToolWebFetch, ToolWebFetchProps, tool_web_fetch, tool_web_fetch_part,
    tool_web_fetch_renderers,
};
pub use tool_web_search::{
    TOOL_WEB_SEARCH_NAMES, ToolWebSearch, ToolWebSearchProps, tool_web_search, tool_web_search_part,
    tool_web_search_renderers,
};
pub use trace::{
    Attempt, Trace, TraceDensity, TraceEntry, TraceItem, TraceStatus, TraceStep, TraceStepProps, trace, trace_item,
    trace_step,
};
pub use trace_group::{TraceGroup, TraceGroupProps, trace_group};
