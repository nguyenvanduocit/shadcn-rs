//! Collaboration gallery pages.

use crate::collaboration::CollabMember;
use crate::gallery::Page;
use crate::stream::{ChatcnStream, script};

/// Agent in channel examples.
pub mod agent_in_channel;
/// Approval routing examples.
pub mod approval_routing;
/// Follow mode examples.
pub mod follow_mode;
/// Handoff to teammate examples.
pub mod handoff_teammate;
/// Live cursors examples.
pub mod live_cursors;
/// Presence stack examples.
pub mod presence_stack;
/// Shared prompts examples.
pub mod shared_prompts;
/// Team activity examples.
pub mod team_activity;
/// Thread comments examples.
pub mod thread_comments;
/// Typing presence examples.
pub mod typing_presence;

/// Registered collaboration gallery pages.
pub const PAGES: &[Page] = &[
    Page::new("presence-stack", presence_stack::render, presence_stack::script),
    Page::new("typing-presence", typing_presence::render, typing_presence::script),
    Page::new("thread-comments", thread_comments::render, thread_comments::script),
    Page::new("approval-routing", approval_routing::render, approval_routing::script),
    Page::new("handoff-teammate", handoff_teammate::render, handoff_teammate::script),
    Page::new("agent-in-channel", agent_in_channel::render, agent_in_channel::script),
    Page::new("team-activity", team_activity::render, team_activity::script),
    Page::new("shared-prompts", shared_prompts::render, shared_prompts::script),
    Page::new("follow-mode", follow_mode::render, follow_mode::script),
    Page::new("live-cursors", live_cursors::render, live_cursors::script),
];

fn person() -> CollabMember {
    CollabMember::new("ines", "Ines Okafor")
}
fn agent() -> CollabMember {
    CollabMember::new("ledger", "Ledger").agent(true)
}
fn conversation() -> ChatcnStream {
    ChatcnStream::play(
        script()
            .user("Order 4471 was charged twice.")
            .assistant()
            .wait(std::time::Duration::from_millis(900))
            .text("The second $84.20 charge is a duplicate.")
            .build(),
    )
}
