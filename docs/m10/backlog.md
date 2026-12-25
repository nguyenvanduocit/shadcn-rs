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

## Verify, then drop or file

- `devtools::tests::a_session_reads_acts_and_writes_signals_by_text` (a click also wrote `pointer`) and
  `devtools::tests::paints_name_what_was_recorded_again` (flaky under load): confirm in K4GREEN's workspace run.
- `gui::interact::TypedInto::field` and `gui::clock::Vsync::ticked` have a `gui_display` type in their public
  signature that an app cannot name, because gui does not re-export it.

## For the user

- VoiceOver listening and real trackpad logs. Replies on Taffy #1418 and AccessKit #871.
- (K4GREEN r2 review, Codex, plausible) compositor/replay.rs:2837 `settle` returns the last frame on timeout without confirming the step's input was handled; a frame number later than `last_sent` proves presentation advanced, not that the input was processed. No replay mismatch reproduced. Fix by an input acknowledgement per step if the fault matrix flakes again.
