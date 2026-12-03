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
];
