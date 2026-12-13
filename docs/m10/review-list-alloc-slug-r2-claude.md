# LIST-ALLOC-SLUG r2 verify (Claude): PASS

Reviewer: Claude subagent a5c2b6abd8705471d. The orchestrator saved this report because the reviewer is read-only.

All five items are FIXED. Nothing regressed.

1. **#1135: FIXED.**
   - **Change.** The window coordinates now hold the published-heights snapshot type (`outputs.rs:154`) instead of a clone of the live tree (`virtual_list.rs:3673`). Layout drops the old snapshot before measuring and restores it afterwards (`:3225`, `:3261`), and a height edit updates both (`:1267`).
   - **Probe** (10k rows, 2,894 runs, 10 rounds): the height write costs 0 allocations.
     - The 2 allocations that remain per first edit come from scheduling the list's update notification. They were already part of the old 8. The rest were sum-tree copies (6 per edit in the handoff), and those are gone.
   - **Test:** `ten_edits_after_laid_out_frames_allocate_nothing` (`list_outputs.rs:889`).
2. **P1: FIXED.**
   - **Change.** A reused glyph's due time only moves later (`slug.rs:95`), and the cache tracks the latest due time (`:93`). `next_wake` (`:147`) wakes at that time.
   - **Test:** `class46_staggered_glyphs_are_released_in_one_idle_wake` (`slug.rs:391`). There is one wake at 1.6 s, then no further deadline and no glyphs left.
3. **N1: FIXED.**
   - The generator edits two rows per round (`list_outputs.rs:1118`). `!is_measured(7)` is checked (`outputs.rs:240`, `:243`).
   - `bind_groups.slug.is_none()` is asserted (`slug.rs:497`).
   - The fast-frames test runs 90 real render frames through begin → age (`slug.rs:457`).
4. **N2: FIXED.** The contract-tests line lists the extra rest and heap tests.
5. **Reviewer snapshot generator:** seeds 1–4 pass plain and cold.

Eleven named tests pass, both plain and with `GUI_COLD_CHECK=1`:
- `empty_tail_splice_keeps_height_reader_asleep`
- `ten_edits_after_laid_out_frames_allocate_nothing`
- `successive_height_publications_leave_single_row_edits_unshared`
- `deferred_publication_keeps_the_captured_height_until_the_next_pass`
- `a_list_without_a_feedback_pass_keeps_one_published_snapshot`
- `class2_9_11_13_57_59_seeded_scroll_outputs`
- the three class46 slug tests
- both `spare_layer_textures_*` tests

## Verdict: PASS
