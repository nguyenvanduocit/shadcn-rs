//! Blocks assembled from the chatcn components.
use super::Page;

/// chatbot example.
pub mod chatbot;
/// coding agent example.
pub mod coding_agent;

/// Block gallery entries in batch order.
pub const PAGES: &[Page] = &[
    Page::new("chatbot", chatbot::render, chatbot::script),
    Page::new("coding-agent", coding_agent::render, coding_agent::script),
];
