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

mod answer_tabs;
mod artifact_card_inline;
mod compare_responses;
mod conversation_divider;
mod export;
mod export_menu;
mod follow_ups;
mod low_confidence;
mod message_audio;
mod message_reactions;
mod message_skeleton;
mod paste_chip;
mod pinned_message;
mod quote_reply;
mod read_along;
mod read_aloud;
mod receipt_chat;
mod structured_answer;
mod thread_summary;
mod translate_toggle;
mod voice_message;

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

pub use answer_tabs::{
    AnswerImage, AnswerStatus, AnswerStep, AnswerStepStatus, AnswerTab, AnswerTabs, AnswerTabsLabels, answer_tabs,
    cite_links,
};
pub use artifact_card_inline::{
    ArtifactCardInline, ArtifactCardInlineLabels, ArtifactChanges, ArtifactKind, ArtifactStatus, InlineArtifactVersion,
    artifact_card_inline, changes_of,
};
pub use compare_responses::{
    Candidate, CandidateBody, CandidateStatus, Choice, CompareHotkeys, CompareResponses, CompareResponsesLabels,
    compare_responses,
};
pub use conversation_divider::{
    ConversationDividerProps, DividerAlign, DividerDate, DividerVariant, conversation_divider, format_divider_date,
    group_digits,
};
pub use export::{
    ExportOptions, ExportTools, export_filename, from_json, to_json, to_markdown, to_print_html, tool_summary,
};
pub use export_menu::{EXPORT_CLOSE_AFTER, ExportFormat, ExportLinkJob, ExportMenu, export_menu};
pub use follow_ups::{FollowUp, FollowUpsIcon, FollowUpsProps, FollowUpsVariant, follow_ups};
pub use low_confidence::{
    LowConfidence, LowConfidenceLabels, LowConfidencePart, Unsure, UnsureAction, low_confidence, unsure_count,
};
pub use message_audio::{AUDIO_TICK, MessageAudio, format_clock, use_message_audio};
pub use message_reactions::{
    MessageReactions, Reaction, ReactionLabels, ReactionOption, message_reactions, reaction_people,
};
pub use message_skeleton::{MessageSkeletonItem, MessageSkeletonProps, message_skeleton};
pub use paste_chip::{
    PasteChip, PasteChipLabels, PasteChipTray, PasteChipVariant, PasteChips, PasteChipsOptions, PastedText,
    guess_language, paste_chip, paste_chip_group, paste_chip_tray, paste_title, use_paste_chips,
};
pub use pinned_message::{
    PINNED_TINT, PinnedItem, PinnedMarks, PinnedMessage, PinnedMessageLabels, pinned_mark, pinned_message,
    use_pinned_marks,
};
pub use quote_reply::{
    ChatcnQuote, QuoteReplyBlockProps, QuoteReplyChip, QuoteReplyTriggerProps, create_quote, quote_reply_block,
    quote_reply_chip, quote_reply_trigger, with_quote,
};
pub use read_along::{
    ReadAlong, ReadAlongLabels, ReadAlongStatus, TimedWord, read_along, read_along_text, time_words, word_at,
};
pub use read_aloud::{
    READ_ALOUD_RATES, ReadAloud, ReadAloudJob, ReadAloudPlayerProps, ReadAloudStatus, format_rate, read_aloud,
    read_aloud_player, read_aloud_sentences, read_aloud_text, sentence_at, spread_timings,
};
pub use receipt_chat::{
    ReceiptChat, ReceiptChatLabels, ReceiptFeed, ReceiptLine, ReceiptMeta, ReceiptStatus, barcode, receipt_chat,
    receipt_lines,
};
pub use structured_answer::{
    StructuredAnswer, StructuredAnswerLabels, StructuredFact, StructuredStatus, structured_answer,
};
pub use thread_summary::{
    FileChange, SummaryFile, SummaryPoint, ThreadSummary, ThreadSummaryProps, ThreadSummaryStatus, thread_summary,
};
pub use translate_toggle::{
    TranslateLanguage, TranslateStatus, TranslateToggle, TranslateToggleLabels, TranslateView, translate_toggle,
};
pub use voice_message::{
    TranscriptStatus, VOICE_MESSAGE_BARS, VOICE_MESSAGE_RATES, VoiceMessage, VoiceMessageLabels, VoiceMessageVariant,
    resample_peaks, voice_message,
};
