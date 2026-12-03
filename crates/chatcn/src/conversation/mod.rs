//! Conversation: the elements of chatcn's Conversation category. Callers write
//! `chatcn::conversation::thinking_indicator(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod glyphs;
mod parts;

mod branch_navigator;
mod checkpoint;
mod compaction_marker;
#[expect(clippy::module_inception, reason = "the element is named as its category")]
mod conversation;
mod empty_state;
mod long_message_collapse;
mod message;
mod message_actions;
mod message_edit;
mod message_error;
mod message_feedback;
mod message_parts;
mod open_in_chat;
mod retry_with_model;
mod scroll_to_bottom;
mod sources_first_answer;
mod streaming_caret;
mod suggestions;
mod system_notice;
mod thinking_indicator;

pub use branch_navigator::{BranchNavigator, branch_navigator};
pub use checkpoint::{CheckpointFile, CheckpointProps, checkpoint, rewind_summary};
pub use compaction_marker::{
    CompactionMarker, CompactionMarkerLabels, CompactionMarkerProps, CompactionStatus, compaction_marker, format_tokens,
};
pub use conversation::{Conversation, ConversationHandle, ConversationProps, conversation, use_conversation};
pub use empty_state::{EMPTY_STATE_SUGGESTIONS, EmptyStateAlign, EmptyStateProps, empty_state};
pub use long_message_collapse::{
    LongMessage, LongMessageLabels, LongMessageProps, collapse_at, hidden_lines, long_message_content,
};
pub use message::{
    Message, MessageAvatar, MessageInfo, MessageLayout, MessageMeta, MessageProps, MessageState, initials, message,
};
pub use message_actions::{
    MessageActions, MessageMenuItem, message_action, message_action_copy, message_action_menu, message_actions,
};
pub use message_edit::{MessageEditProps, message_edit, replaces_label};
pub use message_error::{MessageErrorKind, MessageErrorProps, message_error};
pub use message_feedback::{Feedback, MessageFeedback, ReasonMode, THANKS_FOR, default_reasons, message_feedback};
pub use message_parts::{DataRenderer, MessagePartsProps, TextRenderer, ToolPropsFn, message_parts};
pub use open_in_chat::{ChatProvider, OpenInChatLabels, OpenInChatProps, chat_providers, encode_query, open_in_chat};
pub use retry_with_model::{
    ResponseVersion, ResponseVersions, ResponseVersionsState, RetryMode, RetryModel, RetryWithModelLabels,
    RetryWithModelProps, response_versions, retry_with_model, use_response_versions,
};
pub use scroll_to_bottom::{ScrollToBottomProps, ScrollToBottomWhen, scroll_to_bottom, scroll_to_bottom_label};
pub use sources_first_answer::{
    AnswerSource, SourcesFirstAnswer, SourcesFirstLabels, SourcesFirstProps, SourcesStatus, cite_text,
    sources_first_answer,
};
pub use streaming_caret::{CaretStatus, StreamingCaretProps, caret_side, streaming_caret};
pub use suggestions::{Suggestion, Suggestions, SuggestionsVariant, suggestions};
pub use system_notice::{SystemNoticeProps, system_notice};
pub use thinking_indicator::{ThinkingIndicatorProps, ThinkingVariant, thinking_indicator};
