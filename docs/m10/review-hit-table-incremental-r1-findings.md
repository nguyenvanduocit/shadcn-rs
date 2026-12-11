# HIT-TABLE-INCREMENTAL r1: merged review (2026-12-11)

Brief: docs/m10/review-hit-table-incremental-r1.md. Verdict: **FAIL**. Codex found one IMPORTANT finding. Claude returned PASS, but its NIT 4 is the same defect.

## Codex (24451cf6): FAIL. Full report: docs/m10/review-hit-table-incremental-r1-codex.md

**C1, IMPORTANT, class 13: rounding one row repacks the whole hit space.**
- Repro: a 40-row page; one row's radius goes from 0 to 4. Rect, slop and transform stay equal; only `shape` changes.
- Result: `HitWork { table_walks: 0, index_builds: 1, spaces_built: 1 }`.
- Cause: `paint.rs:2332` sends every changed hit to the index, and `HitIndex::patched` (`clip.rs:1001`, `clip.rs:1009`) marks the space dirty unconditionally.
- The full repro is in the Codex report.

Plausible:
- **P1.** The cold check skips scroll extents for *ordinary* scrollers too, so a wrong `end` would pass (`paint.rs:4797`, `compositor/scroll.rs:1601`).
- **P2.** A patch scans every moving node for endpoints. One endpoint anywhere sends an unrelated patch to the full walk, and the counters do not see the scan (`paint.rs:2292`).
- **P3.** The UI and render threads can contend on the placement mutex (`clip.rs:1090`). No stale or cross-window hit was found.

NIT: the two list UI rows do not assert that the UI commit advanced, or that the scroll offset reached its target (`hit_table_measure.rs:249`).

## Claude (reviewer): PASS (its report, which it could not write itself)

All claims reproduce. Five repros are green:
- extent after the content grows;
- grow, shrink, grow, empty, cold;
- inert, pass-through and invisible toggles go to the walk;
- a looping scale animation plus a sibling resize, cold, 12 ticks, with 0 walks;
- typing plus a nested-scroller resize.

Line by line, `entry()` matches the old `table_entry`. The `Weak` table identity guards against a stale index. Two of the 19 failures were spot-checked and are not caused by this diff.

- **Plausible:** the 2-frame `PLACEMENTS` ring is now shared behind one mutex. If the threads alternate between three or more frame keys, every hit re-places the spaces.
- **NIT 1:** the "zoom anim resting" row should also assert that the commit advanced.
- **NIT 2:** `HitIndex::of`'s fallback, used when a table has no index, builds a fresh index on every hit, uncached and uncounted. The test helper `showing()` (`interact.rs` ~5914) reaches it, so `a_hit_among_twenty_thousand_rows_...` builds a 20k-box index on every hit, and its doc is now false.
- **NIT 3:** same as P1. Only a virtual list's extents are estimates.
- **NIT 4:** same as C1. Check `same_bounds` before marking a space dirty.
- **Out of scope:** a scroller wheeled to 50 is clamped to 20 when its content shrinks, and goes back to 50 when the content grows again. Chrome keeps 20.

## Fix decisions (r2)

- **D1 (C1 / NIT 4): a space is repacked only when its index input changed.**
  - `HitIndex::patched` compares each changed hit's indexed bounds, and its membership in the space, with the stored ones. It marks the space dirty only on a difference.
  - Changes that leave the bounds alone (shape, cursor, wheel, clip, effect, recipients) update the table entry only.
  - Make the Codex repro a permanent test, red first.
  - Extend the generator's edit set with "change a non-bounds field". Its expected `spaces_built` is 0.
- **D2 (P1 / NIT 3): the referee compares every extent it can judge.**
  - Plain scrollers' `max`, `start` and `end` are compared with the cold build.
  - Only a virtual list's estimated extents are exempt. Check those against the list's own live layout range instead of skipping them.
  - `recorded` gets a coverage check: the retained recording covers the presented window.
  - Add a broken variant: a plain scroller with a wrong `end`. It must be caught.
- **D3 (P2): scope the endpoint scan.**
  - The bail to the full walk for "moving node has endpoints" looks only at moving nodes the record visited, or at those whose endpoints changed this frame. It no longer scans all of them.
  - Count the scan in `HitWork`.
  - Test: an endpoint animation in one subtree plus a resize in an unrelated one gives 0 walks.
  - If scoping is unsound for a reason you can show, keep the scan, count it, and say why.
- **D4 (NITs): honest measure rows.**
  - Every UI row asserts that the UI commit advanced.
  - The list rows assert that the presented scroll offset reached the requested value.
  - "zoom anim resting" asserts `now.1 > shown.1`.
- **D5 (Claude NIT 2): no silent uncached build.**
  - The `HitIndex::of` fallback is counted in `HitWork` as an index build.
  - Make the test helper `showing()` call `index_hits()` (claim `crates/gui/src/interact.rs` for that one change), so the 20k-row test's doc is true again.
- **File as issues, not this round:**
  - P3 and the Claude placement-ring note: one issue, owner performance-dx-lead, long-term.
  - The scroll offset going back to 50 after shrink and grow: owner scroll, minor, with Claude's repro description.
