Status: CODED

# CHATCN-B25 Collaboration

The batch contains ten element modules, ten gallery pages and an unwired scenario module. The coder pass used direct rustfmt on the batch files. Cargo, tests, screenshots and verdict are pending verifier work.

## Wiring

Add these module declarations and re-exports to `crates/chatcn/src/collaboration/mod.rs`. The crate root already declares `pub mod collaboration;`.

```rust
mod presence_stack;
mod typing_presence;
mod thread_comments;
mod approval_routing;
mod handoff_teammate;
mod agent_in_channel;
mod team_activity;
mod shared_prompts;
mod follow_mode;
mod live_cursors;

pub use presence_stack::{CollabMember, PresenceMember, PresenceStackLabels, PresenceStackProps, PresenceStackSize, PresenceState, presence_list, presence_stack};
pub use typing_presence::{TypingPresenceLabels, TypingPresenceProps, TypingPresenceTyper, typing_presence};
pub use thread_comments::{ThreadComment, ThreadCommentsLabels, ThreadCommentsProps, ThreadReply, comment_count, thread_comments};
pub use approval_routing::{ApprovalDecision, ApprovalDecline, ApprovalMode, ApprovalRoutingLabels, ApprovalRoutingProps, ApprovalStep, ApprovalStepStatus, approval_routing};
pub use handoff_teammate::{HandoffCandidate, HandoffRequest, HandoffStatus, HandoffSubmission, HandoffTeammateLabels, HandoffTeammateProps, handoff_teammate};
pub use agent_in_channel::{AgentInChannelLabels, AgentInChannelProps, ChannelEvent, ChannelHandoff, ChannelItem, ChannelPost, ChannelPostStatus, ChannelWorking, agent_in_channel, channel_mention};
pub use team_activity::{ActivityDayLabel, TeamActivityEvent, TeamActivityFilter, TeamActivityKind, TeamActivityLabels, TeamActivityProps, TeamActivityStatus, team_activity};
pub use shared_prompts::{SharedPrompt, SharedPromptUse, SharedPromptVariable, SharedPromptsLabels, SharedPromptsProps, shared_prompts};
pub use follow_mode::{FollowMember, FollowModeLabels, FollowModeProps, FollowReason, follow_anchor, follow_marker, follow_mode, follow_mode_sections};
pub use live_cursors::{CursorPosition, CursorSelection, LiveCursor, LiveCursorsLabels, LiveCursorsProps, live_cursors};
```

`crates/chatcn/src/gallery/collaboration/mod.rs` already declares all ten pages and defines its `PAGES`. In `crates/chatcn/src/gallery/mod.rs`, add this alongside the existing category modules.

```rust
pub mod collaboration;
```

Add this entry to the category `PAGES` array in the same file.

```rust
Category {
    title: "Collaboration",
    pages: collaboration::PAGES,
},
```

Add this declaration to `crates/chatcn/tests/it/main.rs`.

```rust
mod collaboration;
```

## Elements and scenario coverage

Source files are under `crates/chatcn/src/collaboration/` and the corresponding gallery files use the same basenames under `crates/chatcn/src/gallery/collaboration/`. The public items are listed in the wiring above. Scenarios live in `crates/chatcn/tests/it/collaboration.rs`.

- `presence_stack.rs` — Keyboard open and Escape dismiss, member names in the list. Scenario `presence_stack_opens_and_escape_dismisses_the_member_list`.
- `typing_presence.rs` — Delay, linger, fixed footer and viewer exclusion. Scenario `typing_presence_debounces_and_lingers_without_announcing_the_viewer`.
- `thread_comments.rs` — Rejected reply, Retry and folding. A reply completion uses a component-owned callback. Scenario `thread_comments_retries_a_rejected_reply_and_folds_after_resolving`.
- `approval_routing.rs` — Scenarios `approval_routing_advances_to_the_next_waiting_step` and `approval_routing_ignores_a_completion_after_authoritative_steps_change`.
- `handoff_teammate.rs` — Scenarios `handoff_teammate_expires_the_undo_window` and `handoff_teammate_moves_the_checked_recipient_with_arrow_keys`.
- `agent_in_channel.rs` — A scripted assistant post updates under the same id. Scenario `agent_in_channel_updates_a_post_under_the_same_id`.
- `team_activity.rs` — Scenarios `team_activity_boots_with_its_controlled_kind_filter` and `team_activity_holds_arrivals_under_the_pointer`.
- `shared_prompts.rs` — Scenarios `shared_prompts_inserts_each_occurrence_of_a_filled_variable` and `shared_prompts_hides_edit_for_a_locked_prompt_until_the_viewer_is_its_owner`.
- `follow_mode.rs` — Direct sections use `follow_anchor`. The caller can supply offsets for nested anchors. Scenarios `follow_mode_stops_on_escape_and_preserves_the_document` and `follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls`.
- `live_cursors.rs` — Scenario `live_cursors_pins_an_offscreen_cursor_and_folds_an_idle_label`.

## Integration notes

- The async reply, approval and handoff interfaces use typed completion callbacks. The transport and authoritative record stay with the caller. A controlled comments model gets committed comments from its owner.
- Date headings default to UTC. The activity feed takes an optional day formatter for the caller's locale or calendar. Name joining defaults to English with conjunctions for French, German and Spanish.
- The gallery examples and scenarios have not been exercised. Verify scroll and focus after virtualization, callback completion after a row or editor unmounts, and cold equivalence at timer boundaries.
- The capture references informed the component structures. The token and motion mapping still needs visual verification against the captured previews.

## Engine gaps

- Live Cursors coalesces local movement using a 16 ms GUI-clock timer. That provides one trailing sample in each timer window. Presentation-synchronized sampling on arbitrary display refresh rates needs a component-owned presentation callback.
