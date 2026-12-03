//! Runs: the elements of chatcn's Runs category. Callers write `chatcn::runs::takeover_banner(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod glyphs;
mod parts;

mod agent_lanes;
mod agent_notification;
mod approval_inbox;
mod approval_mode;
mod background_run;
mod computer_view;
mod permission_mode;
mod questionnaire;
mod run_inbox;
mod takeover_banner;

pub use agent_lanes::{AgentLane, AgentLanes, AgentLanesProps, Better, LaneMetric, LaneStatus, agent_lanes};
pub use agent_notification::{
    AgentNotice, AgentNoticeKind, AgentNotificationsProps, AgentNotifier, NoticeAction, NoticeLifetime, NoticePosition,
    agent_notification, use_agent_notifier,
};
pub use approval_inbox::{ApprovalInbox, ApprovalInboxProps, ApprovalScope, PendingApproval, approval_inbox};
pub use approval_mode::{
    ApprovalGrant, ApprovalGrants, ApprovalGrantsProps, ApprovalMode, ApprovalModeOption, ApprovalModeProps, GrantKind,
    GrantScope, HardBlockNoticeProps, approval_grants, approval_hard_blocks, approval_mode, approval_modes,
    default_hard_blocks, hard_block_notice,
};
pub use background_run::{
    BackgroundRun, BackgroundRunData, BackgroundRunProps, BackgroundRunStatus, RunSteps, background_run,
};
pub use computer_view::{
    ComputerAction, ComputerActionKind, ComputerFrame, ComputerView, ComputerViewProps, ComputerViewStatus, Screen,
    computer_view,
};
pub use permission_mode::{
    PermissionMode, PermissionModeOption, PermissionModeProps, full_access_mode, next_permission_mode, permission_mode,
    permission_modes,
};
pub use questionnaire::{
    Answer, Question, QuestionKind, QuestionOption, Questionnaire, QuestionnaireAnswers, QuestionnaireProps,
    describe_answer, questionnaire,
};
pub use run_inbox::{RunFilter, RunInbox, RunInboxProps, run_inbox};
pub use takeover_banner::{TakeoverBannerProps, TakeoverMode, TakeoverVariant, takeover_banner};
