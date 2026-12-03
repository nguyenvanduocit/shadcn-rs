//! Runs pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod agent_lanes;
pub mod agent_notification;
pub mod approval_inbox;
pub mod approval_mode;
pub mod background_run;
pub mod computer_view;
pub mod permission_mode;
pub mod questionnaire;
pub mod run_inbox;
pub mod takeover_banner;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("takeover-banner", takeover_banner::render, takeover_banner::script),
    Page::new("permission-mode", permission_mode::render, permission_mode::script),
    Page::new("background-run", background_run::render, background_run::script),
    Page::new("run-inbox", run_inbox::render, run_inbox::script),
    Page::new(
        "agent-notification",
        agent_notification::render,
        agent_notification::script,
    ),
    Page::new("approval-mode", approval_mode::render, approval_mode::script),
    Page::new("approval-inbox", approval_inbox::render, approval_inbox::script),
    Page::new("questionnaire", questionnaire::render, questionnaire::script),
    Page::new("agent-lanes", agent_lanes::render, agent_lanes::script),
    Page::new("computer-view", computer_view::render, computer_view::script),
];
