//! Chat layouts: whole chat surfaces arranged around an app (a drawer, a launcher, a floating window, threads,
//! a canvas, a command bar, a terminal), each composed from the kit's conversation, messages and composer.
//!
//! Every layout takes the chat as the kit's contract (messages, a `StreamStatus`, an error with Try again, Stop,
//! the draft controlled or not) through the same setters.

pub(crate) mod core;
pub mod glyphs;

mod agent_timeline_layout;
mod ask_popover;
mod branches;
mod canvas_chat;
mod copilot_drawer;
mod tree_chat;

pub use agent_timeline_layout::{
    AgentTimelineLabels, AgentTimelineLayout, TimelineAction, TimelineEvent, TimelineKind, TimelineRow, TimelineState,
    TimelineTimestamp, agent_timeline_layout, day_label, format_gap, time_label, timeline_rows,
};
mod docs_ask;
mod focus_chat;
mod launcher_widget;
mod mini_chat;
mod notch_chat;
mod split_threads;
mod spotlight_chat;
mod terminal_chat;
mod threaded_chat;

pub use ask_popover::{AskPopover, AskPopoverLabels, ask_popover, selected_quote};
pub use branches::{BranchLabels, BranchNode, BranchSend, BranchStatus};
pub use canvas_chat::{CanvasChat, CanvasPosition, canvas_chat};
pub use copilot_drawer::{
    COPILOT_FLASH, COPILOT_SHEET_BELOW, COPILOT_WIDTH, CopilotContextItem, CopilotDrawer, CopilotDrawerLabels,
    CopilotMemory, CopilotMode, copilot_drawer, copilot_drawer_trigger, copilot_target, reads_label, resized,
};
pub use docs_ask::{
    Cited, DOCS_ASK_MARK, DocsAsk, DocsAskLabels, DocsAskSend, DocsHeadings, DocsQuote, DocsScope, cited_runs,
    docs_ask, docs_heading,
};
pub use focus_chat::{
    FOCUS_CHAT_JITTER, FOCUS_CHAT_SETTLE, FocusChat, FocusChatLabels, focus_chat, turns_before_latest_question,
};
pub use launcher_widget::{
    LAUNCHER_SHEET_BELOW, LauncherSide, LauncherWidget, LauncherWidgetLabels, launcher_label, launcher_widget,
};
pub use mini_chat::{LayoutPlacement, MiniChat, MiniChatCorner, MiniChatLabels, mini_chat, pill_line};
pub use notch_chat::{
    NOTCH_FINISHED, NOTCH_HOLD, NotchChat, NotchChatLabels, NotchPhase, first_sentence, notch_chat, notch_phase,
    notch_shape,
};
pub use split_threads::{
    SPLIT_STACK_BELOW, SendTo, SplitPane, SplitThreads, SplitThreadsLabels, send_targets, split_threads,
};
pub use spotlight_chat::{
    EscapeStep, SpotlightAction, SpotlightChat, SpotlightChatLabels, escape_step, spotlight_chat,
};
pub use terminal_chat::{
    TERMINAL_FOLD_LINES, TerminalChat, TerminalChatLabels, TerminalCommand, TerminalRun, Tone, ansi_runs, output_text,
    telling_arg, terminal_chat,
};
pub use threaded_chat::{
    CanThread, THREAD_TAKEOVER_BELOW, ThreadedChat, ThreadedChatLabels, Threads, replies_label, threaded_chat,
};
pub use tree_chat::{TreeChat, TreeMapPosition, tree_chat};
