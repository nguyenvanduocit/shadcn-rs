# Backlog (deduplicated 2026-11-29)

Items the ledger does not track yet. New findings go to `docs/issues.tsv` through `guard.py issue`, not here.
On 2026-11-29 duplicates were merged and finished items dropped: the CLIP task built the GPU clip tree,
nested rounded clips and the shared wheel hit test; the underline follows Chrome's `auto` rule
(text/mod.rs:3799); `TextSystem::inline_boxes` and the per-record `placed` Vec are gone; the frame node
no longer clones its content String; the shadcn-rs-0c handoff is void.

## Fold into a task when it starts

- **S8 / S9 (verdict):** CardDemo scores 52 against vega. MessageScrollerDemo/Streaming wraps its first line
  earlier than Chrome ("scroll" moves to line 2, 39–40 % differ), a line-break width mismatch. Avatar and
  translucent-menu pages wait on `overlay_border` and `backdrop`. FADE_REVEAL and motion defaults move to
  Design; remove bubble.rs `primary_tint` workaround. `theme()`/`Colors` stay until S8; components that read
  `theme()` in render still re-render on a scheme switch.
- **S8 (render-time Interaction):** table_row and checkbox `look()` make 6 signals per render (120k live
  signals, +190 MB heap, table cycle 1.4→2.0 s). Make them once in setup. stress churn `click Mount` sits at
  88,288 of an 89,000 budget for the same reason.
- **S8 (purity):** shadcn resizable.rs:244 `watch(new, old)` passes the old min/max to `set_constraints`.
  primitives drawer.rs:663/:1269 `frontmost_height()` keeps a removed front drawer's height.
- **S10 (icons):** 10 upstream-missing icon names are `#` comments in better.tsv; make them entries once
  the verdict runs per icon library. S4: record the deliberate grey hue difference in better.tsv.
- **V12 / perf (S2):** a hover frame still allocates about 5 KB on the UI thread (paint recording 4,280 B,
  frame report 1,056 B). Needs display-list reuse and commit buffers returned from the render thread.
- **Text, large documents (M17 or a text task):** per-keystroke O(n) copy of the field value (edit.rs:68),
  needs a rope; caret geometry hashes the whole line on a shape-cache hit (text/mod.rs:1815, :838); a11y
  selection-only update copies the value and rebuilds children (access.rs:971, :1167).
- **Input (Chrome parity):** a raw touch Ended reaches `on_touch` after the tap's mouse down and click
  (interact.rs, test near 3291); Chrome sends touchend first. Add a test for a long press with no handler then a
  move past slop. A mouse button held while a finger taps loses its press.
- **Small:** box `TextBody` in the canvas Body enum (8 bytes spare under `large_enum_variant`). Text
  decorations keep a fixed stack of 3 boxes; revisit if real nesting needs more. Gate-fix nits from wave B:
  dead `LayoutTree.scope`; icons/mod.rs repeats its doc comment and needs `compile_error!` with no icon
  feature; value.rs tests lack restyle-before cases. DateField/TimeField: a press beside the segments of an
  unavailable field focuses the first segment (test).
- **Reactive (T-094):** a tracked run (`RenderNode::track`) that writes twice behind a computed it read can lose later
  writes, as effects did. Bind getters refuse such writes always, renders in debug builds only.

- **Telemetry, visits lost with their frames (engine lane, gui contract):** a page visit reaches RUM only inside a
  frame record (`rum.rs` `Rum::frame`). When the 64-block pool is full, `Out::write` drops the frame and counts it in
  `frames_dropped`, but nothing says how many visits went with it, and A, lost B, A reads as one visit.
  - Evidence (2026-12-25, debug, HEAD 5d737048, 2,001 visits, one a frame, no pause): 5 of 5 runs that crossed a 10 s
    window boundary lost 68 to 149 frames in a row (load 54 to 67) with `dropped.rum` 0; views + `dropped.rum` was
    1,855 to 1,934 of 2,001, frames + `frames_dropped` always 2,001.
  - Cause of that stall: one ledger file update per queued event (about 505 of 585 ms sampled), now one per group.
    Any other stall of about 0.53 s at 120 Hz still does it, for a visit that lies wholly inside the gap.
  - Design: number each visit on the UI side, carry the number in the frame record, start a view on a new number
    rather than a new page id, and count the gaps in `dropped.views`. The pool also shows its latest number at close,
    or visits lost at the end stay unseen.

- **Telemetry, the end of a run is lost when the process exits without dropping `Telemetry`:** the open window (frame
  records, presents, profile, drop counts: at most 10 s of the session, plus frames held for a present) and what RUM
  and app events queued since the last send (at most the 5 s interval) are only in memory until then.
  - `gui::run` ends in `std::process::exit` (`crates/gui/src/window.rs:2158`, `run_field`), as
    `crates/gui-telemetry/src/lib.rs:267` says.
  - macOS, Cmd+Q and the app menu's Quit, `run_until_closed` included: winit 0.30.13's default menu sends AppKit's
    `terminate:` (`platform_impl/macos/menu.rs:71`), which exits the process after `applicationWillTerminate`
    (`app_state.rs:166`), so the event loop never returns and nothing after `run_until_closed` runs. gui handles no
    `LoopExiting`. Read from the code (2026-12-25), not run.
  - A place to stop the threads and drop telemetry before that exit is the thing to design.
- **Telemetry, lost visits, runs still open (needs a quiet machine on mains power):** the ledger fix is proved by its
  write count (`a_send_of_many_events_writes_the_days_ledger_once_per_group`), not by timing. Not run: 5 window-boundary
  runs before and 5 after it, the same visits in a release build (an earlier count of 1,835 of 2,001 is unexplained),
  and visits paced at 120 Hz with the 5 s interval.
- **Telemetry wakeups (performance pass, D475):** `idle_wakeups` in FIELD-OBS-MEASURE reads `Feed::wakes`, which counts
  only the wakes the UI side asks for. A wake by the worker's own timer does not show there; `Telemetry::wakes` counts
  every wake. Measure D300's "0 per idle second, at most 4 per active second" with that.

## Verify, then drop or file

- `devtools::tests::a_session_reads_acts_and_writes_signals_by_text` (a click also wrote `pointer`) and
  `devtools::tests::paints_name_what_was_recorded_again` (flaky under load): confirm in K4GREEN's workspace run.
- `gui::interact::TypedInto::field` and `gui::clock::Vsync::ticked` have a `gui_display` type in their public
  signature that an app cannot name, because gui does not re-export it.

## For the user

- VoiceOver listening and real trackpad logs. Replies on Taffy #1418 and AccessKit #871.
- (K4GREEN r2 review, Codex, plausible) compositor/replay.rs:2837 `settle` returns the last frame on timeout without confirming the step's input was handled; a frame number later than `last_sent` proves presentation advanced, not that the input was processed. No replay mismatch reproduced. Fix by an input acknowledgement per step if the fault matrix flakes again.
