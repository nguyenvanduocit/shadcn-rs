# L2-COUNTS-C r1, Claude review (copied by the orchestrator)

PASS. No IMPORTANT findings. The repro file `crates/gui/tests/repro_l2c_claude.rs` was run and deleted; no issue
was filed.

## How the shapes were judged
On all four schedules, each shape must meet three conditions:
- its boxes equal those of the broken variant `set_whole_ratio_runs(true)`;
- every node has `passes().layouts` ≤ 1;
- `check_passes` reports nothing.

The judgement catches the bug: under the broken variant the same shapes show double layouts. For example, a
90-child column-wrap above BATCH_NODES has 30 nodes laid out twice. With the fix, no node is laid out twice on any
schedule. The repro passes 5/5 plain and 5/5 with `GUI_COLD_CHECK=1`, and the batched variant passes.

The task's own tests were rerun: typed_layout 4/4 and `--doc NodeStyle` 3/3.

## Hunt items
1. **Early stop.** No unlaid or wrong child was found.
   - Probed: column and row wraps at widths 40, 60 and 100; max-height between the ratio's height and the
     content's; min-height 200; wrap-reverse; nowrap; an absolute child; nested ratio wraps; a percentage-height
     child; fill columns; baseline rows; 90 children; a live ratio flip compared with a cold rebuild.
   - The baseline rows had three baseline items on one line, and the cache served the later layout. Codex's case
     differs: a `50%`-height child with two baseline items, which the cache cannot serve.
   - The stopped run's `HIDDEN` output never leaves `with_ratio`.
   - `take_plans` and `give_plans` stay paired.
2. **The two call sites agree.** Both use `Ratio::stands`.
3. **The gate and broken variant are real.** `set_whole_ratio_runs` is test/testing only. Without it,
   `runs_may_stop()` is the constant `true`.
4. **The seal is complete.** `Token` is in a private `mod seal`, has a crate-private field, is re-exported only
   `pub(crate)`, and has no constructor or blanket impl. No `testing` re-export reaches it.
5. **Issue 97's closure holds.** Issue 1027's Given/When/Then can be checked.

## NITs
- N1. typed_layout.rs:5375 and the body of issue 1027 cite `l2-counts-c-seedscan.log`, which git ignores. The
  committed file is `.txt`.
- N2. The one-layout gate reads `Passes::layouts`, which is counted only under `debug_assertions`. A release run of
  the generator passes the gate without checking it.
- N3. The ADR says a block with a ratio still lays its children out twice. That could not be reproduced in six
  shapes: each laid its children out once. Either give the claim a repro or drop it.
- N4. `runs_may_stop()` reads a thread-local wherever `gui/testing` is on as a normal dependency. The cost is
  negligible.

Classes probed: 4, 9, 11, 12, 13, 26, 28, 45, and the threat model (hostile style).
