You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except repro tests.
- You may add a temporary repro only as a new file `crates/gui/tests/poc_hti_<you>.rs` or `crates/shadcn/tests/poc_hti_<you>.rs` (<you> = codex or claude; a Claude reviewer may use the `repro_` prefix). Remove it when done.
- Do not edit any other file.
- No git writes.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-HTI-<you>.
- No /tmp. No full suites.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

## Scope

Task HIT-TABLE-INCREMENTAL. Engine lane, decision D341 (docs/decisions.tsv).

Spec:
- docs/research-2026-12-10-gpui-bounds-tree.md, section (h) "T3".
- Issues 918, 956, 957 and 958. Read them with `python3 .claude/guard/guard.py issues HIT-TABLE-INCREMENTAL`.
- The rule: rebuild only the hit spaces whose boxes changed, patch the table instead of walking the whole frame, and keep it equal to a cold full walk after every frame.

Files:
- crates/gui/src/paint.rs
- crates/gui/src/clip.rs
- crates/gui/src/clip/index_gen.rs
- crates/gui/src/compositor/mod.rs
- crates/gui/src/inspect.rs
- crates/shadcn/tests/hit_table_measure.rs

The diff is about 1600 lines. Notes:
- Research note: docs/research-2026-12-11-hit-table-incremental.md
- Handoff: docs/m10/hit-table-incremental-handoff.md

Ignore docs/m10/build-speed-plan-2026-12-11.md; it is not part of this task.

## Design (engineer's)

- **Painter.** One `entry()` decides a node's table entries, for both the walk and the patch. `patch_tables` rewrites only the entries of nodes the record visited. It falls back to the full walk when:
  - an entry is added or removed;
  - routing changes (cursor, wheel, instance, scroller, modal floor);
  - a moving node has endpoints or a grid change.
- **Index.** A `HitSpace` per transform space.
  - `HitIndex::rebuilt` repacks only the spaces whose boxes changed, shares the rest, and keeps the space tree.
  - The per-thread cache is gone. The painter makes the index once with its table, and the commit carries it to the presented frame. Both threads share one index.
- **Cold referee.** It now also compares the hit, text, scroll, moving and drawing tables by value. It skips a scroller's `recorded` range and its extents (`max`, `start`, `end`), on the grounds that they hold history (the window last recorded, a virtual list's estimates), not frame values.

## Engineer's claims

1. The patch never leaves a table that differs from a full walk. The cold referee and its 8 broken variants back this.
2. An index rebuilt from the previous one always equals a fresh build. The generator runs 300 seeds × 12 edits; its broken variant, which forgets one moved box, is caught.
3. One index is shared per table across threads.
   - `one_table_hit_from_two_threads_is_indexed_once`: 1 build.
   - `two_windows_..._each_use_their_own_index`: 2 builds.
4. HIT-MEASURE, before → after:

   | Case | Before (walks/builds) | After (walks/builds/spaces packed) |
   |---|---|---|
   | list wheel ui | 10/10 | 0/0/10 |
   | list scroll ui | 10/10 | 0/0/10 |
   | zoom anim resting | 10/0 | 0/0/0 |
   | layout-anim | 10/10 | 0/10/10 |
   | list window ui (new) | — | 10/10/20 |

5. Not met, filed to the architect: when the window shifts, the frame is still walked and the list's content space is packed again.
6. Filed as already failing on HEAD 4d4695f3: 19 gui tests and one timing bound.

## Look for

- **Patch correctness (classes 11, 26).** Can any change escape both `patch_tables` and the full-walk fallback, so that the table drifts from a cold walk? Candidates:
  - a box changes but its node was not visited;
  - a clip or transform above it changes;
  - a node is removed or reordered;
  - z-order or `top` changes;
  - an exit ghost;
  - a modal or layer change.

  Try to construct one and show hit ≠ the painted shape.
- **The referee exclusion.** Is skipping `recorded`, `max`, `start` and `end` sound? Could a real bug in those fields now pass cold unseen, for example a wrong scroll extent that changes where a hit lands? Construct a case if you can.
- **Rebuilt == fresh.** Find an edit sequence where `HitIndex::rebuilt` differs from `HitIndex::build`, such as space removal, a space tree reshaped, NaN or infinite boxes (see class 26 and the T1 generator rules), or loose boxes that become finite.
- **Sharing across threads (classes 16, 29).**
  - Does the index carried with the commit always match the table it is used with? A stale index on the render thread after a newer commit would be a bug.
  - Can two windows share wrongly?
  - Is anything held behind a lock on the hot path?
- **Cost (class 13).** Is there any new per-frame allocation or O(N) work on a steady frame, or on a frame where nothing hit-relevant changed?
- **Measure honesty.** Do the 0/0 rows assert real compositor and UI frames, not trivial ones?
- **The 19 pre-existing failures.** Spot-check two or three on HEAD's code path to confirm they are not caused by this diff.

You may run:
- filtered `paint::` and `clip::` tests, plain and with GUI_COLD_CHECK=1;
- the generator test;
- the harness: `cargo test --release -p shadcn --test hit_table_measure -- --ignored --nocapture --test-threads=1`;
- your repro.

## Final answer

- Verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope.
- Each important finding needs its class, code path, repro code and repro output.
- Confirm the repro is removed.
- Be concise. Write the report to docs/m10/review-hit-table-incremental-r1-<you>.md if you can write files.
