Status: CODED

# CHATCN-B48 · Microinteractions 3

The batch supplies 19 source modules, 19 gallery pages, and 30 headless scenarios. Rustfmt and the file inventory passed. Cargo, scenario execution, gallery playback, and visual verdict are left to the verifier.

## Wiring after B47

Append to `crates/chatcn/src/microinteractions/mod.rs`.

```rust
mod wave_to_text;
pub use wave_to_text::{wave_to_text, WaveToTextProps, WaveToTextStatus, WaveLevel};
mod agent_toast;
pub use agent_toast::{agent_toast, AgentToastProps, AgentToastStatus};
mod citation_bloom;
pub use citation_bloom::{citation_bloom, CitationBloomProps, CitationBloomSource};
mod apply_to_file;
pub use apply_to_file::{apply_to_file, ApplyToFileProps, ApplyToFileStatus, ApplyToFileLabels, ApplyToFileTabProps, apply_to_file_tab};
mod approve_stamp;
pub use approve_stamp::{approve_stamp, ApproveStampProps, ApproveStampStatus, ApproveStampAlign, ApproveStampLabels};
mod auto_run_timer;
pub use auto_run_timer::{auto_run_timer, AutoRunTimerProps, AutoRunTimerStatus};
mod subagent_bud;
pub use subagent_bud::{subagent_bud, SubagentBudProps, SubagentBudAgent};
mod context_pour;
pub use context_pour::{context_pour, ContextPourProps};
mod summarize_squeeze;
pub use summarize_squeeze::{summarize_squeeze, SummarizeSqueezeProps, SummarizeSqueezeMode};
mod length_drag;
pub use length_drag::{length_drag, LengthDragProps, LengthDragSentence};
mod tone_dial;
pub use tone_dial::{tone_dial, ToneDialProps, ToneDialVariant};
mod source_stack;
pub use source_stack::{source_stack, SourceStackProps, SourceStackItem};
mod page_flip_reader;
pub use page_flip_reader::{page_flip_reader, PageFlipReaderProps, PageFlipReaderPage};
mod budget_brake;
pub use budget_brake::{budget_brake, BudgetBrakeProps};
mod task_dock;
pub use task_dock::{task_dock, TaskDockProps, TaskDockTask};
mod rewind;
pub use rewind::{rewind, RewindProps, RewindMessage};
mod barge_in;
pub use barge_in::{barge_in, BargeInProps, BargeInSpeaker};
mod credit_spend;
pub use credit_spend::{credit_spend, CreditSpendProps};
mod thread_bump;
pub use thread_bump::{thread_bump, ThreadBumpProps, ThreadBumpThread};
```

Append these declarations to `crates/chatcn/src/gallery/microinteractions/mod.rs`.

```rust
pub mod wave_to_text;
pub mod agent_toast;
pub mod citation_bloom;
pub mod apply_to_file;
pub mod approve_stamp;
pub mod auto_run_timer;
pub mod subagent_bud;
pub mod context_pour;
pub mod summarize_squeeze;
pub mod length_drag;
pub mod tone_dial;
pub mod source_stack;
pub mod page_flip_reader;
pub mod budget_brake;
pub mod task_dock;
pub mod rewind;
pub mod barge_in;
pub mod credit_spend;
pub mod thread_bump;
```

Append these entries inside that file's existing `PAGES` array. The existing Microinteractions category covers the new pages.

```rust
    Page::new("wave-to-text", wave_to_text::render, wave_to_text::script),
    Page::new("agent-toast", agent_toast::render, agent_toast::script),
    Page::new("citation-bloom", citation_bloom::render, citation_bloom::script),
    Page::new("apply-to-file", apply_to_file::render, apply_to_file::script),
    Page::new("approve-stamp", approve_stamp::render, approve_stamp::script),
    Page::new("auto-run-timer", auto_run_timer::render, auto_run_timer::script),
    Page::new("subagent-bud", subagent_bud::render, subagent_bud::script),
    Page::new("context-pour", context_pour::render, context_pour::script),
    Page::new("summarize-squeeze", summarize_squeeze::render, summarize_squeeze::script),
    Page::new("length-drag", length_drag::render, length_drag::script),
    Page::new("tone-dial", tone_dial::render, tone_dial::script),
    Page::new("source-stack", source_stack::render, source_stack::script),
    Page::new("page-flip-reader", page_flip_reader::render, page_flip_reader::script),
    Page::new("budget-brake", budget_brake::render, budget_brake::script),
    Page::new("task-dock", task_dock::render, task_dock::script),
    Page::new("rewind", rewind::render, rewind::script),
    Page::new("barge-in", barge_in::render, barge_in::script),
    Page::new("credit-spend", credit_spend::render, credit_spend::script),
    Page::new("thread-bump", thread_bump::render, thread_bump::script),
```

Append to `crates/chatcn/tests/it/main.rs`.

```rust
mod microinteractions_b48;
```

## Inventory

Each filename exists in the source and gallery directories. The scenarios live in `crates/chatcn/tests/it/microinteractions_b48.rs`. The exports above identify the public API.

- `wave_to_text.rs` · `wave_to_text_shows_its_state`, `wave_to_text_completed_frame_does_not_record_paint`. Samples host input in a bounded ring every 50 ms while listening. Recognition and capture remain with the host. Verify that sampling stops on Done and that the transcript is announced once.
- `agent_toast.rs` · `agent_toast_shows_its_state`, `agent_toast_reports_only_one_decision_for_a_question`. Keeps the row mounted across statuses. A question and decision id key the approval guard, and progress updates do not change the spoken step.
- `citation_bloom.rs` · `citation_bloom_shows_its_state`, `citation_bloom_applies_both_hover_delays`. Uses shadcn placement, focus and Escape. The host opens URLs. Verify the hover delays and controlled rejection of an open request.
- `apply_to_file.rs` · `apply_to_file_shows_its_state`. The host applies and undoes patches. The overlay uses local bounds, and the standalone tab reports added and removed counts.
- `approve_stamp.rs` · `approve_stamp_shows_its_state`. The retained card carries a finite landing animation and deterministic stipple. Verify the spoken decision and the reduced-motion appearance.
- `auto_run_timer.rs` · `auto_run_timer_shows_its_state`, `auto_run_timer_keeps_the_remaining_time_when_hovered`, `auto_run_timer_cancel_cannot_be_overtaken_by_its_old_deadline`. An owned deadline pauses for hover or focus within the row. Cancelling retires the deadline before notifying the host.
- `subagent_bud.rs` · `subagent_bud_shows_its_state`. Windowed cards animate only a newly introduced id. The parent and each child use the B46 run mark.
- `context_pour.rs` · `context_pour_shows_its_state`. Unknown capacity, approach, and over-limit are distinct. Changes in used context highlight the newly occupied portion of the meter.
- `summarize_squeeze.rs` · `summarize_squeeze_shows_its_state`. The document and summary share a retained container. The outgoing representation becomes inert and leaves the accessibility tree immediately.
- `length_drag.rs` · `length_drag_shows_its_state`, `length_drag_adds_ranks_without_reordering_sentences`. Counts distinct ranks and renders visible sentences in document order. The keyboard and drag share one bounded update path.
- `tone_dial.rs` · `tone_dial_shows_its_state`, `tone_dial_keyboard_reaches_the_last_stop`. Uses the repository's word diff to distinguish changed spans. Shared text remains unmarked. This implementation does not interpolate individual glyph positions.
- `source_stack.rs` · `source_stack_shows_its_state`. Limits the visible glyph stack and windows the complete source list. Hover, focus, click, and Escape update the disclosure.
- `page_flip_reader.rs` · `page_flip_reader_shows_its_state`. Projects the two faces with a horizontal scale. Reading status is independent of the decorative book.
- `budget_brake.rs` · `budget_brake_shows_its_state`, `budget_brake_compares_the_amount_before_rounding_the_meter`. Checks the original amount against the cap before meter rounding. A host callback can pause execution when the cap is reached.
- `task_dock.rs` · `task_dock_responds_to_press`, `task_dock_restores_retained_content`. Keeps the task subtree mounted and inert while docked. The card and tab animate at their own positions.
- `rewind.rs` · `rewind_shows_its_state`, `rewind_ignores_the_deadline_of_a_replaced_request`. Moves the visible cutoff newest-first. The operation owns a timer keyed to the checkpoint and transcript identity, so replacement cancels the old completion.
- `barge_in.rs` · `barge_in_shows_its_state`. Uses live host levels and retargets a critically damped split from the current sampled position.
- `credit_spend.rs` · `credit_spend_shows_its_state`. Animates a decrease and can fly its cost to supplied local geometry. The accessibility meter reports the actual balance during the effect.
- `thread_bump.rs` · `thread_bump_shows_its_state`, `thread_bump_selects_the_moved_thread_by_identity`. Windows the supplied newest-first list and derives row movement by stable id. Retargeting starts from the current offset.

## Engine and host gaps

- Audio amplitudes and transcript results come from the host. The components do not perform recording or transcription.
- Shared flights use the B46 overlay helper. The apply and credit widgets accept explicit local geometry. Task Dock uses local transforms because the card cannot query arbitrary destination geometry.
- Citation Bloom uses the existing popover's available-side placement and scale/fade. The stamp grain is a retained dot pattern and the book is a 2D projection.
- Tune glide, clipping and intermediate motion against the gallery captures after wiring. The most important runtime checks are pause/resume accounting, decision latches, focus return, reduced motion and idle paint.
