# LIST-EXTENT-CAP r1, Codex slot (fresh Claude per D456, a7d045ac71976c0bd)

**Verdict: PASS (provisional).**

The build volume hung after about 10 minutes, so the runtime hunt did not run.

The only test run that completed was `cargo test -p gui --lib extent_cap`: 5/5 passed, covering the 4 broken
variants and the model.

## Repro to rebuild once the volume is back

The repro was written to `repro_list_extent_cap_codexslot.rs` and then deleted. It covered:

- **Eviction during a wheel step.** Tall rows, then short rows past 8,192, with a far pin. Each wheel step checks
  the row moves by exactly the wheel delta, measured from the frame with `locate`.
- **Evicted rows.** A jump back to an evicted row, then `scroll_to` to an evicted row on a pass that evicts again.
- **Follow-end growth** past the cap.
- **Reorder** with a perfect shuffle.
- **`sum_tree`** against a vector model, with a clone held across writes.
- **Tree bytes** at the cap.

## Findings (none IMPORTANT, none PLAUSIBLE)

1. **Visible rows never move.**
   - Every pivot is a built row in `[w.first, w.last)`, and the whole span is protected.
   - `scroll_to` targets the origin, which is protected.
   - Pins and `Stick::Row` are protected.
2. **Steady frame cost.** A steady frame does one compare.
   - **NIT, by design.** The hysteresis holds only while the protected set is under 6,144. Above that, the
     sub-pixel D458 workload can evict every frame. D451 accepts this.
   - **NIT, class 28.** `KEEP_RUNS` at its real value is not locked: an 8,191 variant would still pass `list_heap`.
3. **`sum_tree` split.**
   - Order is correct, and summaries are rebuilt.
   - "Never reallocates past MAX" is false. `Arc::make_mut` clones at length capacity and then doubles, and
     `fix_underflow`'s `append` doubles too. Filed, minor, owner PERF-DX.
4. **Cold path vs live (class 11).**
   - The cold path gets the post-eviction tree and `evict_due` through `ForkClone`.
   - The hook reports the anchor, not the origin the code used.
5. **Dropped request target is not a real gap.**
   - `take_window` refuses a plan whose request revision is stale, and `compute_at` always builds the target, so
     protecting the target cannot be observed.
   - The tie probe tests the origin role.
   - **NIT.** `caught()` passes on any panic, so it does not show which assertion caught each variant.
6. **`list_heap`.**
   - Not re-measured.
   - The method matches the claim, and red-before-green is shown.
   - **NIT.** There is no planted leak variant in the capped case.

**D459.** The one-edge rule was checked case by case across `Visible::at`, the fast path, the slow path and the
referee.

**#1161.** The assert is present.

## Out of scope, filed (PERF-DX, minor)

- **The cap is enforced only at a measure write that changes a height (class 9).**
  - `ListState::reorder` can overshoot to about 2× the measured rows.
  - A `reorder_with` commit of lent heights has no bound at all.
- **Leaf capacity can exceed MAX** (item 3 above).

Failure classes probed: 11, 13, 28, 37, 9, 34, 12, 64.
