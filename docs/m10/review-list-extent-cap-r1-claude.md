# LIST-EXTENT-CAP r1, Claude reviewer (a8994df0004c58346)

**Verdict: PASS (provisional, by reading only).**

The build volume `/Volumes/Build` hung partway through the review: listing the agents directory blocked. No repro
ran, so no finding can be IMPORTANT.

## Findings

1. **PLAUSIBLE coverage gap: D451 C4 is only partly judged.**
   - `extent_cap.rs` checks:
     - the eviction set against the model;
     - one reference row moving by exactly −d, on wheel steps only;
     - jump landing;
     - cold equality.
   - It does not check:
     - a follow-end or `Stick::End` step (`at_end` and the arm state while evicting);
     - a `lend_heights` step across an eviction (`lent = None` at `virtual_list.rs:233-236`, after which
       `reorder_with` should refuse);
     - whether a pin step that evicts holds the rows in view still.
   - The code looks correct, but taking either part out would not be caught. r2 should add these checks to the
     generator, or show that a broken variant (a loan kept live) is caught.
2. **NIT.** The handoff says a leaf "never reallocates past MAX". The split itself is correct (`sum_tree.rs:178-192`).
   But `fix_underflow`'s `a.append(b)` can grow a leaf's capacity to 64 on eviction. The budget holds on list_heap
   at 324,912 B.
3. **Out of scope, filed (PERF-DX, long-term).**
   - `reorder` and `reorder_with` do not set `evict_due`. A sort can grow one run into about 2M runs, which stay
     until the next measure.
   - Evicting about M stretches in one batch then costs roughly 660 entry visits each.
4. **NIT.** The heap gate passes by 524 B: 11,746,673 against 11,747,197.
5. **NIT.** When protected rows alone exceed the cap (sub-pixel lists), every measure write evicts every
   unprotected run. That freezes the snapshot and ends loans, so a worker sort could never commit while the user
   scrolls. The ADR wording ("evicts as usual after the protected set shrinks") differs from the code. The code
   does stay within max(8,192, protected).
6. **PRE-EXISTING.** #1167: `reorder_with` on an unmounted list freezes the old tree (from c22f0463). Agreed with the
   engineer.

## Checked by reading, no defect found

- **C3 order:** the stretches cut by protected ranges, the lower-index tie and the symmetric distance all match
  the model.
- **Protected set:** the window span with its gaps, the pins, the origin and `Stick::Row`. The pivot is always a
  built row.
- **Last pass:** controlled by `can_relayout()`, with `evict_due` kept.
- **Steady frame:** one compare, no allocation.
- **Hook independence (class 11):** the hook takes `position.anchor()` on its own. `EvictDropTarget` is caught by
  the tie probe and by op 8.
- **D459:** the edge test in `Visible::at` (`first_reaching(end)`) matches the referee's `tops[i] >= end`. The fast
  path and the slow path share `e`.
- **#1161:** the `entries_max <= 16,384` assert is present.

Failure classes probed: 11, 12, 13, 37, 64.
