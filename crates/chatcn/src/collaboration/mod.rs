//! Collaboration: the elements of chatcn's Collaboration category, laid out as [`crate::composer`] is.

mod agent_in_channel;
mod approval_routing;
mod follow_mode;
mod handoff_teammate;
mod live_cursors;
mod presence_stack;
mod shared_prompts;
mod team_activity;
mod thread_comments;
mod typing_presence;

pub use agent_in_channel::{
    AgentInChannelLabels, AgentInChannelProps, ChannelEvent, ChannelHandoff, ChannelItem, ChannelPost,
    ChannelPostStatus, ChannelWorking, agent_in_channel, channel_mention,
};
pub use approval_routing::{
    ApprovalDecision, ApprovalDecline, ApprovalMode, ApprovalRoutingLabels, ApprovalRoutingProps, ApprovalStep,
    ApprovalStepStatus, approval_routing,
};
pub use follow_mode::{
    FollowMember, FollowModeLabels, FollowModeProps, FollowReason, follow_anchor, follow_marker, follow_mode,
    follow_mode_sections,
};
pub use handoff_teammate::{
    HandoffCandidate, HandoffRequest, HandoffStatus, HandoffSubmission, HandoffTeammateLabels, HandoffTeammateProps,
    handoff_teammate,
};
pub use live_cursors::{
    CursorPosition, CursorSelection, LiveCursor, LiveCursorsLabels, LiveCursorsProps, live_cursors,
};
pub use presence_stack::{
    CollabMember, PresenceMember, PresenceStackLabels, PresenceStackProps, PresenceStackSize, PresenceState,
    presence_list, presence_stack,
};
pub use shared_prompts::{
    SharedPrompt, SharedPromptUse, SharedPromptVariable, SharedPromptsLabels, SharedPromptsProps, shared_prompts,
};
pub use team_activity::{
    ActivityDayLabel, TeamActivityEvent, TeamActivityFilter, TeamActivityKind, TeamActivityLabels, TeamActivityProps,
    TeamActivityStatus, team_activity,
};
pub use thread_comments::{
    ThreadComment, ThreadCommentsLabels, ThreadCommentsProps, ThreadReply, comment_count, thread_comments,
};
pub use typing_presence::{TypingPresenceLabels, TypingPresenceProps, TypingPresenceTyper, typing_presence};
