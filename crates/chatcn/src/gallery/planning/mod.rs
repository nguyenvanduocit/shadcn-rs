//! Planning pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod agent_card;
pub mod context_meter;
pub mod handoff;
pub mod plan;
pub mod queued_messages;
pub mod subagent;
pub mod task;
pub mod todo_list;
pub mod workflow;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("task", task::render, task::script),
    Page::new("todo-list", todo_list::render, todo_list::script),
    Page::new("plan", plan::render, plan::script),
    Page::new("subagent", subagent::render, subagent::script),
    Page::new("handoff", handoff::render, handoff::script),
    Page::new("context-meter", context_meter::render, context_meter::script),
    Page::new("queued-messages", queued_messages::render, queued_messages::script),
    Page::new("agent-card", agent_card::render, agent_card::script),
    Page::new("workflow", workflow::render, workflow::script),
];
