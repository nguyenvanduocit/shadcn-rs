//! Agents: the elements of chatcn's Agents category. Callers write `chatcn::agents::tool_call(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod glyphs;
pub(crate) mod parts;

pub(crate) mod renderers;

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

mod agent_config_editor;
mod agent_fleet;
mod agent_heartbeat;
mod agent_hierarchy;
mod agent_kanban;
mod agent_schedule;
mod mcp_server_manager;
mod memory_inspector;
mod multi_model_race;
mod reasoning_budget_bar;
mod session_state_badge;
mod tool_browser;
mod tool_fallback;
mod tool_mcp;
mod tool_registry;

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

pub use agent_config_editor::{
    AgentConfig, AgentConfigEditor, AgentConfigEditorProps, AgentConfigVersion, ConfigOption, PublishReply, WordChange,
    agent_config_editor, estimate_tokens, word_diff,
};
pub use agent_fleet::{AgentFleetProps, FleetAgent, FleetEnvironment, FleetUsage, agent_fleet};
pub use agent_heartbeat::{
    AgentHeartbeatLabels, AgentHeartbeatProps, AgentHeartbeatTraceProps, HEARTBEAT_STALE_AFTER, HeartbeatEvent,
    HeartbeatKind, agent_heartbeat, agent_heartbeat_trace, format_quiet,
};
pub use agent_hierarchy::{AgentHierarchyProps, HierarchyNode, agent_hierarchy};
pub use agent_kanban::{AgentKanbanProps, KanbanAgent, KanbanColumn, KanbanIssue, agent_kanban};
pub use agent_schedule::{
    AgentSchedule, AgentScheduleProps, AgentScheduleValue, agent_schedule, check_cron, format_run, next_runs,
    parse_schedule_words, schedule_words,
};
pub use mcp_server_manager::{McpServer, McpServerManagerProps, McpServerStatus, McpTransport, mcp_server_manager};
pub use memory_inspector::{
    InspectedMemory, MemoryInspectorProps, MemoryScope, MemorySource, format_ago, memory_inspector,
};
pub use multi_model_race::{
    MultiModelRaceLabels, MultiModelRaceProps, RaceLane, RaceStatus, format_race_time, multi_model_race, ordinal,
};
pub use parts::{format_count, format_tokens_compact};
pub use reasoning_budget_bar::{
    ReasoningBudgetProps, ReasoningBudgetStatus, ReasoningEffortChoice, ReasoningEffortPicker,
    ReasoningEffortPickerProps, reasoning_budget_bar, reasoning_budget_ring, reasoning_effort_picker,
};
pub use session_state_badge::{
    SessionSpan, SessionState, SessionStateBadgeProps, SessionStateRingProps, SessionStateSize,
    SessionStateSummaryProps, SessionStateTimelineProps, SessionStateVariant, format_span, session_state_badge,
    session_state_ring, session_state_summary, session_state_timeline,
};
pub use tool_browser::{
    BrowserScreen, BrowserStep, BrowserStepKind, BrowserStepStatus, BrowserView, TOOL_BROWSER_NAMES, ToolBrowser,
    ToolBrowserProps, tool_browser, tool_browser_part, tool_browser_renderers,
};
pub use tool_fallback::{
    ToolFallback, ToolFallbackProps, tool_fallback, tool_fallback_part, tool_fallback_renderers, tool_fallback_summary,
    tool_fallback_word,
};
pub use tool_mcp::{
    TOOL_MCP_NAMES, ToolMcp, ToolMcpProps, mcp_output_text, split_mcp_name, tool_mcp, tool_mcp_part, tool_mcp_renderers,
};
pub use tool_registry::{RegistryTool, ToolRegistryProps, ToolRisk, format_error_rate, format_latency, tool_registry};
