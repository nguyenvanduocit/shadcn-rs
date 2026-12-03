//! Planning: the elements of chatcn's Planning category. Callers write `chatcn::planning::task(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod agent_card;
mod context_meter;
mod glyphs;
mod handoff;
mod plan;
mod queued_messages;
mod subagent;
mod task;
mod todo_list;
mod workflow;

pub use agent_card::{AgentCard, AgentCardProps, AgentCardVariant, AgentStatus, agent_card};
pub use context_meter::{
    Compacted, ContextCompactionDividerProps, ContextMeterProps, ContextMeterVariant, ContextSegment,
    compact as compact_tokens, context_compaction_divider, context_meter, grouped as grouped_tokens,
};
pub use handoff::{HandoffProps, HandoffStatus, handoff};
pub use plan::{Plan, PlanProps, PlanState, PlanStep, plan};
pub use queued_messages::{QueueMode, QueueStatus, QueuedMessage, QueuedMessages, UNDO, queued_messages};
pub use subagent::{Subagent, SubagentProps, SubagentStatus, SubagentStep, subagent};
pub use task::{Task, TaskProps, TaskStatus, task, task_status_glyph};
pub use todo_list::{TodoItem, TodoList, TodoListProps, TodoListVariant, todo_list};
pub use workflow::{Workflow, WorkflowEdge, WorkflowNode, WorkflowProps, workflow};

/// An element's props source, read at call time: a handler reads its callback from here, never from a `Computed`
/// over the props (a `Callback` compares equal, so a `Computed` would keep the first handler).
pub(crate) struct Latest<T: 'static>(gui::Signal<gui::value::Value<T>>);

impl<T: 'static> Clone for Latest<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Latest<T> {}

impl<T: Clone + 'static> Latest<T> {
    /// Keep `props`. Make it in the element's setup.
    pub(crate) fn new(props: gui::value::Value<T>) -> Self {
        Self(gui::Signal::new(props))
    }

    /// What the props hold now, untracked.
    pub(crate) fn now<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let v = self.0.with_untracked(Clone::clone);
        gui::untrack(|| f(&crate::read(&v)))
    }
}
