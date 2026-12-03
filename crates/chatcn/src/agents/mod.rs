//! Agents: the elements of chatcn's Agents category. Callers write `chatcn::agents::tool_call(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod tool_call;

pub use tool_call::{ToolCall, ToolCallProps, ToolCallVariant, tool_call};
