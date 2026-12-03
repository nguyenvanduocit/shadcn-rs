//! Agents pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod samples;

pub mod citation;
pub mod reasoning;
pub mod run_status;
pub mod sources;
pub mod step_timer;
pub mod tool_bash;
pub mod tool_call;
pub mod tool_code_exec;
pub mod tool_file_edit;
pub mod tool_file_read;
pub mod tool_file_write;
pub mod tool_search_code;
pub mod tool_web_fetch;
pub mod tool_web_search;
pub mod trace;
pub mod trace_group;

pub mod agent_config_editor;
pub mod agent_fleet;
pub mod agent_heartbeat;
pub mod agent_hierarchy;
pub mod agent_kanban;
pub mod agent_schedule;
pub mod mcp_server_manager;
pub mod memory_inspector;
pub mod multi_model_race;
pub mod reasoning_budget_bar;
pub mod session_state_badge;
pub mod tool_browser;
pub mod tool_fallback;
pub mod tool_mcp;
pub mod tool_registry;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("tool-call", tool_call::render, tool_call::script),
    Page::new("trace", trace::render, trace::script),
    Page::new("trace-group", trace_group::render, trace_group::script),
    Page::new("reasoning", reasoning::render, reasoning::script),
    Page::new("step-timer", step_timer::render, step_timer::script),
    Page::new("run-status", run_status::render, run_status::script),
    Page::new("sources", sources::render, sources::script),
    Page::new("citation", citation::render, citation::script),
    Page::new("tool-web-search", tool_web_search::render, tool_web_search::script),
    Page::new("tool-web-fetch", tool_web_fetch::render, tool_web_fetch::script),
    Page::new("tool-file-read", tool_file_read::render, tool_file_read::script),
    Page::new("tool-file-edit", tool_file_edit::render, tool_file_edit::script),
    Page::new("tool-file-write", tool_file_write::render, tool_file_write::script),
    Page::new("tool-search-code", tool_search_code::render, tool_search_code::script),
    Page::new("tool-bash", tool_bash::render, tool_bash::script),
    Page::new("tool-code-exec", tool_code_exec::render, tool_code_exec::script),
    Page::new("tool-mcp", tool_mcp::render, tool_mcp::script),
    Page::new("tool-fallback", tool_fallback::render, tool_fallback::script),
    Page::new("tool-browser", tool_browser::render, tool_browser::script),
    Page::new(
        "session-state-badge",
        session_state_badge::render,
        session_state_badge::script,
    ),
    Page::new("agent-heartbeat", agent_heartbeat::render, agent_heartbeat::script),
    Page::new(
        "reasoning-budget-bar",
        reasoning_budget_bar::render,
        reasoning_budget_bar::script,
    ),
    Page::new("tool-registry", tool_registry::render, tool_registry::script),
    Page::new(
        "mcp-server-manager",
        mcp_server_manager::render,
        mcp_server_manager::script,
    ),
    Page::new("memory-inspector", memory_inspector::render, memory_inspector::script),
    Page::new("agent-schedule", agent_schedule::render, agent_schedule::script),
    Page::new("agent-hierarchy", agent_hierarchy::render, agent_hierarchy::script),
    Page::new("agent-kanban", agent_kanban::render, agent_kanban::script),
    Page::new(
        "agent-config-editor",
        agent_config_editor::render,
        agent_config_editor::script,
    ),
    Page::new("agent-fleet", agent_fleet::render, agent_fleet::script),
    Page::new("multi-model-race", multi_model_race::render, multi_model_race::script),
];
