//! Blocks: the elements of chatcn's Blocks category, laid out as [`crate::composer`] is.

mod chatbot;
pub use chatbot::{
    BlockAttachment, BlockChatActions, BlockPrompt, BlockSlot, BlockUpload, ChatbotHeader, ChatbotProps, chatbot,
};
mod coding_agent;
pub use coding_agent::{CodingAgentProps, CodingWorkspace, CodingWorkspaceTab, coding_agent};
