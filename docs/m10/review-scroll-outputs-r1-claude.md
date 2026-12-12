# SCROLL-OUTPUTS r1 Claude review

**Verdict: FAIL.** One IMPORTANT finding, reproduced plain and cold. The build used `SHADCN_RS_AGENT=SCROLL-OUTPUTS`.
The repro file `crates/gui/tests/repro_scroll_outputs_claude.rs` has been deleted.

## IMPORTANT 1: a list command called inside an effect subscribes that effect to the list's outputs, so the effect undoes the reader's scrolling

**Classes:** systemic; 57 and 59. The reviewer also proposes a new class (below).

**Code path:**
1. `runtime.rs:3182`: `observing()` returns `active_sub != NONE || feedback.is_some()`. An ordinary `Effect` body
   therefore counts as observing.
2. `virtual_list.rs:1945` (`observed`) routes five getters to the tracked published signals:
   - `len` (:1953), `offset_of` (:1995) and `row_height` (:2004) read heights;
   - `viewport_height` (:2338) and `view_top` (:2780) read view.
3. `scroll_into_view` (:2763-2776) is a command, but it calls all five getters. An effect that calls it subscribes to
   heights and view.
4. A reader wheel publishes a new `view` (`outputs.rs:244`). The effect re-runs and scrolls back to the row in the same
   frame, so the reader's wheel never shows.

**Repro:**
- Command: `GUI_COLD_CHECK=<0|1> SHADCN_RS_AGENT=SCROLL-OUTPUTS cargo test -p gui --features testing --test repro_scroll_outputs_claude -- --nocapture --test-threads=1`
- Setup: 100 rows of 20 px in a 100 px viewport. An effect calls `list.scroll_into_view(target.get())` with target 10.
  The reader then wheels up 60.

Output, plain and cold:

```
untracked=false: after reveal top 120; after wheel up 60: top 120, effect runs 4   <- FAIL (expected 60, runs 1)
untracked=true:  after reveal top 120; after wheel up 60: top 60,  effect runs 1   (control)
```

A second variant, an effect that appends a row and then reveals it, re-ran 4 times instead of 2. In one run the engine
reported a pass-limit fault against this ordinary app code: `post-layout writer at repro...:112 in a frame reaching the
4-pass limit`.

**Fix direction:**
- Commands (`scroll_into_view`, and Select's `reveal_row` and `step`) read live state untracked.
- The getter rule applies to getters, not to every read made while a subscriber is active.
- Inside a tracked effect, a command reads the previous frame's snapshot instead of its own pending jump. That breaks the
  handoff's promise that imperative code can read pending jumps.

**Proposed new failure class, "A command that subscribes its caller":** an imperative request reads through tracked
getters, so an effect that calls it re-runs on every publication and re-issues the request against the reader.

## NIT

- **The thumb lags one frame at the pass limit.** See `virtual_list.rs:1738` and :3255-3264. In the chained four-pass
  frame the thumb is at y 4.40 where the reference is 5.20. The next frame corrects it. The cold check agrees with the
  stale value because it reads the same signal.
- **`reveal_child` (`scroll.rs:684`)** lacks `#[track_caller]` and `self.used()`. All the reviewer's `reveal_child`
  probes passed: before first layout, a repeat request, a request already at target, a removed key that returns, and a
  wheel cancelling a pending request.

## File as issue: evidence for #1117

- `outputs.rs:179` publishes `Heights(s.extents.clone())` on every pass. While that clone is held, the next height edit
  copies the tree path instead of editing in place (`Arc::make_mut`, `sum_tree.rs:175`, :198, :230, :251, :257, :273).
- Measured on a 10k-row tree with 2,000 measured rows: 10 single-row edits cost 10 allocations without a held snapshot
  and 83 with one. About 3 of those come from the test's own `Vec` growing, which leaves roughly 7 extra allocations
  per edit.
- Smaller contributors: the `pins` `Vec` collected each pass, and the boxed `fork_clone` on the last pass.

## Probed with no finding

- **Timing:** publication happens only in `after_layout`.
- **Checks and forks:** the repros give the same result under `GUI_COLD_CHECK=1`.
- **Disposal:** liveness is checked before the hook runs.
- **Growth per frame:** the writers list is cleared each frame.
- **Wheel counting:** the axis permission is unchanged.
- **Getters:** every public getter subscribes.
- **Removed methods:** `take_wheeled` and `reach` have no callers outside gui.
- **Callers:** the chatcn changes are consistent.
- **Select mixed-height cold mismatch:** fixed.
- **Referees:** they judge from the frame tree. The reviewer was read-only, so it did not run the three broken variants.

**FAIL**
