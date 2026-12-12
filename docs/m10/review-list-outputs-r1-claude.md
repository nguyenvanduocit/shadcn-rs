# LIST-OUTPUTS r1: Claude review (round 1 hunt)

Saved by the orchestrator, because the reviewer agent cannot write files.

**Verdict: PASS.** No IMPORTANT finding. There are 2 MINOR findings, 1 PLAUSIBLE, 3 NITs and 1 issue filed for HANDLE-WORKLIST.

Build key: the reviewer used `SHADCN_RS_AGENT=LIST-OUTPUTS`, the task's own key under D348. `list_outputs::` passed 10/10, plain and cold.

## Checks against the brief
1. **Outputs.** All writes go through one batch outside the list borrow (`outputs.rs:140-150`, called at `virtual_list.rs:638`). The reviewer checked four cases:
   - `focused_row` changes run the owner once each;
   - an edge wheel releases a Row hold and publishes Free;
   - a same-frame read sees the new top;
   - a feedback loop is named at the pass limit.
2. **Stick.** The reviewer judged against the frame tree plus its own height model:
   - Row with UntilPlaced or WhileGrowing at the Start, Center and End edges lands within 0.25 px of the target;
   - End on an empty list then follows incoming data;
   - `follow_tail(false)` publishes Free.
3. **Failure classes.**
   - 1: an owner panic in a pass that also places another list leaves the other list correct.
   - 2: re-entry is handled.
   - 3: an owner that disposes its own list mid-publication causes no panic.
   - 9, 13, 37 and 57 were reviewed.
4. **Class 35.** The seeded replay judges against the presented frame and the test's own 24 px model (`list_outputs.rs:435-486`, `:662-692`). It never reads engine rules.
5. **Steady cost.**
   - A resting list does 0 setups, unmounts, bindings, `list_measure` and `hover_at`, and runs 0 owners at 1k and 100k rows.
   - STEADY_INSTR `list_take` went from 371 to 3,170 because of the stamp check added in 83c31cc1. That is not from this diff, and the total fell from 115,000 to 95,483.
6. **API.** It matches ADR-0054 §2.1–2.2, plus `set_stick`, which is the programmatic command D412 implies. The snapshot is updated.

## MINOR
- **M1.** A one-shot `set_stick(Row{then_end:false})` turns follow off (`virtual_list.rs:2361`). `jump_to` and `scroll_to_row_centred` keep it (`:2648`, `:2708`), and re-arming needs `s.follow` (`:3151`).
  - Repro: `follow_tail(true)`, then `scroll_to_end`, then `set_stick(Row{10, Start, UntilPlaced, then_end:false})`, then wheel back to the end, then append 10 rows. Output: `stick=Free offset=1900 follows_tail=false`.
  - The ADR does not say how follow permission relates to a programmatic Row command.
- **M2 (class 11). The generator does not reach several Stick paths.**
  - Targets fall in rows 60–860 of at least 1,000, so end space is never above 0.
  - Row height equals the estimate.
  - `then_end` is always false, rows never grow, and no wheel happens during a Row hold.
  - ADR §5's broken variants are not engine-path switches that the seeded referee is shown to catch.

## PLAUSIBLE (not run, so not IMPORTANT)
- **P1. The contract-tests list is incomplete (D375).** The change alters `wants_end` (`(follow && pinned)` becomes `stick == End`), the end-hold rule and the source of `focused_row`. These tests are missing from the list:
  - primitives/tests/structure.rs:1072-1084
  - gui/tests/cold_focus_within.rs:217
  - message_scroller.rs tests
  - shadcn/tests/flow_content.rs
  - virtual_list.rs:4347 `a_followed_tail_stays_in_view_as_rows_arrive`

  Confirmed behaviour change:
  - With `follow_tail(true)` and a manual `set_end_space(40)`, a reader who leaves the end, returns, and then sees rows appended does not follow.
  - Output: `space=40 ... after append=1940 (following: 2040) stick=Free`.
  - The re-arm requires `end_space == 0` (`:3151`).
  - Message-scroller uses this pair (`message_scroller.rs:534`, `:606-627`).

## NIT
- **N1.** An owner effect that writes any signal forces another layout pass. Over 4 frames of 40 px wheel on a 1,000-row list: 8 hook iterations with no owner, 8 with a read-only owner, 10 with an owner that writes a signal nobody reads. This is by design (ADR §2.1). Filed for HANDLE-WORKLIST.
- **N2.** `ScrollHandle::reset()` clears `follow_end` (`scroll.rs:515`), but its doc comment does not say so.
- **N3.** `derive`'s closure goes through the generic private helper `projection` (`outputs.rs:183-190`). That is monomorphised per closure, and the edge scan misses it (a class 14 scan gap). The cost is negligible.

## Dropped
- A 4 px gap under the last row with End. This is descendant text overflow, which is Chrome behaviour.
- `view().top` differs from the scroll offset on estimated heights. Both are in the same estimated band.
