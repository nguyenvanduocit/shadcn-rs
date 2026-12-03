//! Conversation: the elements of chatcn's Conversation category. Callers write
//! `chatcn::conversation::thinking_indicator(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod thinking_indicator;

pub use thinking_indicator::{ThinkingIndicatorProps, ThinkingVariant, thinking_indicator};
