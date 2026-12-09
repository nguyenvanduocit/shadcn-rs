Status: CODED

# CHATCN-B47 · Microinteractions 2

The batch supplies 19 source modules, 19 gallery pages, and 30 scenarios. Rustfmt and the file inventory passed. The source, gallery pages, and scenarios are unwired. Cargo, tests, and visual verdict were deferred to the verifier.

## Wiring after B46

Append to `crates/chatcn/src/microinteractions/mod.rs`.

```rust
mod erase_wipe;
pub use erase_wipe::{erase_wipe, EraseWipeProps};
mod chip_reorder;
pub use chip_reorder::{chip_reorder, ChipReorderProps, ChipReorderKind, ChipReorderItem};
mod done_bell;
pub use done_bell::{done_bell, DoneBellProps};
mod pull_refresh;
pub use pull_refresh::{pull_refresh, PullRefreshProps};
mod swipe_reply;
pub use swipe_reply::{swipe_reply, SwipeReplyProps, SwipeReplySide, MicrointeractionContent};
mod message_delete;
pub use message_delete::{message_delete, MessageDeleteProps};
mod stretch_switch;
pub use stretch_switch::{stretch_switch, StretchSwitchProps};
mod rubber_tabs;
pub use rubber_tabs::{rubber_tabs, RubberTabsProps, RubberTabsItem};
mod odometer_pager;
pub use odometer_pager::{odometer_pager, OdometerPagerProps};
mod focus_accordion;
pub use focus_accordion::{focus_accordion, FocusAccordionProps, FocusAccordionItem};
mod dither_upload;
pub use dither_upload::{dither_upload, DitherUploadProps, DitherUploadFile, DitherUploadChannel};
mod hold_to_run;
pub use hold_to_run::{hold_to_run, HoldToRunProps, HoldToRunStatus, HoldToRunTone, HoldToRunLabels};
mod slide_to_approve;
pub use slide_to_approve::{slide_to_approve, SlideToApproveProps, SlideToApproveStatus, SlideToApproveLabels};
mod regenerate_stack;
pub use regenerate_stack::{regenerate_stack, RegenerateStackProps, RegenerateStackVersion};
mod trace_outline;
pub use trace_outline::{trace_outline, TraceOutlineProps, TraceOutlineLabels};
mod upload_resolve;
pub use upload_resolve::{upload_resolve, UploadResolveProps, UploadResolveStatus, upload_resolve_previews};
mod branch_fork;
pub use branch_fork::{branch_fork, BranchForkProps, BranchForkMessage};
mod remember_flight;
pub use remember_flight::{remember_flight, RememberFlightProps, RememberFlightMemory};
mod stop_snap;
pub use stop_snap::{stop_snap, StopSnapProps, StopSnapStatus};
```

Append these declarations to `crates/chatcn/src/gallery/microinteractions/mod.rs`.

```rust
pub mod erase_wipe;
pub mod chip_reorder;
pub mod done_bell;
pub mod pull_refresh;
pub mod swipe_reply;
pub mod message_delete;
pub mod stretch_switch;
pub mod rubber_tabs;
pub mod odometer_pager;
pub mod focus_accordion;
pub mod dither_upload;
pub mod hold_to_run;
pub mod slide_to_approve;
pub mod regenerate_stack;
pub mod trace_outline;
pub mod upload_resolve;
pub mod branch_fork;
pub mod remember_flight;
pub mod stop_snap;
```

Append these entries inside the existing `PAGES` array in that file. The B46 category entry covers both batches.

```rust
    Page::new("erase-wipe", erase_wipe::render, erase_wipe::script),
    Page::new("chip-reorder", chip_reorder::render, chip_reorder::script),
    Page::new("done-bell", done_bell::render, done_bell::script),
    Page::new("pull-refresh", pull_refresh::render, pull_refresh::script),
    Page::new("swipe-reply", swipe_reply::render, swipe_reply::script),
    Page::new("message-delete", message_delete::render, message_delete::script),
    Page::new("stretch-switch", stretch_switch::render, stretch_switch::script),
    Page::new("rubber-tabs", rubber_tabs::render, rubber_tabs::script),
    Page::new("odometer-pager", odometer_pager::render, odometer_pager::script),
    Page::new("focus-accordion", focus_accordion::render, focus_accordion::script),
    Page::new("dither-upload", dither_upload::render, dither_upload::script),
    Page::new("hold-to-run", hold_to_run::render, hold_to_run::script),
    Page::new("slide-to-approve", slide_to_approve::render, slide_to_approve::script),
    Page::new("regenerate-stack", regenerate_stack::render, regenerate_stack::script),
    Page::new("trace-outline", trace_outline::render, trace_outline::script),
    Page::new("upload-resolve", upload_resolve::render, upload_resolve::script),
    Page::new("branch-fork", branch_fork::render, branch_fork::script),
    Page::new("remember-flight", remember_flight::render, remember_flight::script),
    Page::new("stop-snap", stop_snap::render, stop_snap::script),
```

Append to `crates/chatcn/tests/it/main.rs`.

```rust
mod microinteractions_b47;
```

## Inventory

Each filename exists in both the source and gallery directories. Scenario names refer to `crates/chatcn/tests/it/microinteractions_b47.rs`.

- `erase_wipe.rs` · `erase_wipe_shows_its_state`, `erase_wipe_preserves_edits_made_during_the_animation`. Takes a retained TextField. An edit revision, field identity and IME check protect new text during the wipe.
- `chip_reorder.rs` · `chip_reorder_shows_its_state`, `chip_reorder_escape_cancels_keyboard_grab`. Uses a horizontal scrolling lane of equal-width chips. Identity survives reordering, and Escape drops the preview without calling the owner.
- `done_bell.rs` · `done_bell_shows_its_state`. The bell and ring use a finite response to a rising count. No audio is played.
- `pull_refresh.rs` · `pull_refresh_responds_to_activation`, `pull_refresh_reports_one_request_while_pending`. The provided at_top value gates the drag. Refresh uses ActionReply, with one request in flight.
- `swipe_reply.rs` · `swipe_reply_shows_its_state`, `swipe_reply_short_drag_cancels_long_drag_replies`. Checks gesture direction before claiming the press. Enter and R call the same reply action as a committed swipe.
- `message_delete.rs` · `message_delete_shows_its_state`, `message_delete_undo_cancels_the_removal_deadline`. The undo deadline starts on entry to the deleted state. The original subtree stays mounted and leaves input and accessibility while deleted.
- `stretch_switch.rs` · `stretch_switch_responds_to_activation`. The visual flood and knob both follow the same progress. Controlled state remains the host's decision after release.
- `rubber_tabs.rs` · `rubber_tabs_shows_its_state`, `rubber_tabs_keeps_pressed_arrow_selection`. Uses shadcn tabs with kept panels and independently moving underline edges. Rebuilding the set of tab identities rebuilds the shadcn root.
- `odometer_pager.rs` · `odometer_pager_shows_its_state`. Uses integer interpolation for the middle digits and stable slots for far jumps. Selection and keyboard submission use actual page numbers.
- `focus_accordion.rs` · `focus_accordion_responds_to_activation`. Provides a named region and explicit trigger relationship. Supports both supplied pieces and sentence splitting.
- `dither_upload.rs` · `dither_upload_shows_its_state`, `dither_upload_applies_its_rules_to_drop_and_picker`. Validates both picker and drop events through FileRules. Can prepare monochrome and palette passes from RGBA, and accepts a FileDrop adapter.
- `hold_to_run.rs` · `hold_to_run_shows_its_state`, `hold_to_run_tap_and_repeat_cannot_confirm_twice`. A scoped timer tracks the initiating pointer or key. Early release, blur, command changes and auto-repeat cannot confirm it twice.
- `slide_to_approve.rs` · `slide_to_approve_shows_its_state`, `slide_to_approve_end_confirms_once_until_status_changes`. Checks a measured drag and release projection. Enter and End use the same guard. The host supplies the reading direction.
- `regenerate_stack.rs` · `regenerate_stack_responds_to_activation`. Keeps version subtrees mounted. Only the front version can take input or appear in the accessibility tree.
- `trace_outline.rs` · `trace_outline_shows_its_state`, `trace_outline_finished_frame_records_nothing`. Draws one perimeter in retained geometry. Unknown progress laps while running, and an error preserves the last reported progress.
- `upload_resolve.rs` · `upload_resolve_shows_its_state`, `upload_resolve_prepares_five_steps_and_rejects_invalid_pixels`. The RGBA helper prepares five resolutions. Progress selects a held image, and the perimeter can update independently.
- `branch_fork.rs` · `branch_fork_shows_its_state`. Windowed thread rows keep their own stable identities. The branch action uses the current row id and inserts the host's branch content.
- `remember_flight.rs` · `remember_flight_shows_its_state`. Uses the B46 arc helper with a request revision. A save receipt is separate from a flight and expires independently.
- `stop_snap.rs` · `stop_snap_shows_its_state`. A streaming caret becomes a stopped receipt only after a Stopped transition. The supplied stop-square bounds are local to the marker.

## Engine and host gaps

- Native file-picker and file-drop delivery use the composer's `FileDrop` API. RGBA construction is provided for processed thumbnails and dither passes. Native filesystem and URL loading are host responsibilities.
- The erase overlay uses a retained draft copy. The field adapter cannot apply a per-line clip to an arbitrary external editor. The memory and stop flights take local geometry from the host.
- Pointer controls use GUI drag capture and explicit directional gates. The host supplies scroll-top state and reading direction where needed. Verify nested touch scrolling and pointer capture transfer on a device.
- Chip reordering uses fixed lane geometry to project neighboring chips. Motion approximations remain in the deletion collapse, liquid stretch, disclosure focus, and approval fill. Verify their timing and reduced-motion behavior from rendered scenes.
