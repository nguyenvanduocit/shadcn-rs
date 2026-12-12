# LIST-HEAP-GROWTH r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** LIST-HEAP-GROWTH, issue 34.
- Issue 34 says: if you repeat a scroll over the same rows of a 10M-row list (50 wheel steps, then a jump back),
  the live heap grows about 2.3 MB per round.
- Canonical sources:
  - the brief and the results section of `docs/m10/list-heap-growth-handoff.md`;
  - `docs/research-2026-12-12-list-heap.md`;
  - D347, which moved this task forward.

**Scope** (uncommitted diff of these paths):
- `crates/gui/src/compositor/scroll.rs`
- `crates/gui/src/compositor/mod.rs`
- `crates/gui/src/compositor/tests.rs`
- `crates/gui/tests/list_heap.rs`, a new file
- the research note and the handoff

## What the engineer reports

**Diagnosis** (dhat on HEAD 7c36def9, debug and release):
- `Scenario::reports` grows 182,610 B per round. It keeps every frame report until `take_reports` is called; this is
  documented and only tests use it, so it was left as is. The engineer says it explains nearly all of the issue's
  2.3 MB, because frame reports were larger when the issue was filed.
- The compositor's scroll histories (`Scrolls::moves`, `Gesture::recent`, `GestureMotion::recent`) grow 24 B per
  wheel step without end. They drop only by time, and a scripted or replayed clock stands still. Their per-step
  `retain` also costs more as the list grows.
- The layout tables `by_path` and `by_id`, and `Painter::blank`, grow once each, as late as round 53, and stay flat
  until round 200. The engineer left them as bounded.

**Fix:**
- After each push, `keep_newest` keeps the newest `RECENT_STEPS = 64` steps, in addition to the time windows.
- This is the count bound that Flutter, FerroUI and Slint use (they keep 20), and our `ScrollPredictor` already has
  one.

**Tests:**
- Four `list_heap` class-13 tests:
  - the issue's shape;
  - a shrink, a far jump and a remount;
  - 4 seeds of random rounds;
  - a referee proof.
- One compositor unit test.
- How the referee judges:
  - It reads the process's live heap after each round, not the compositor's own records.
  - Rounds 64 to 128 may add at most 8 KB.
  - The broken variant `gui::compositor::set_unbounded_steps(true)`, available under test/testing only, is caught.
  - Cold runs check 2 rounds cold, without judging the heap.
  - Debug judges only the issue's shape and the referee proof; release judges all four.

**Measures:** allocations per frame, mounts and unmounts, hit_table_measure and data_measure are all unchanged.

## Hunt for
1. **Is the issue really closed?**
   - Is `Scenario::reports` truly test-only? Does any app path (`shadcn::run`, the docs app, the field and telemetry
     path, replay or fork) keep frame reports or a similar per-frame store without a bound?
   - Does the issue's own shape, run through the real app loop rather than `Scenario`, now hold a flat heap?
   - Are the "grows once" tables (`by_path`, `by_id`, `Painter::blank`) really bounded? Look for a workload where
     they grow with distinct rows visited, such as a far jump to new rows each round, instead of with the window
     size.
2. **Is the count bound correct?**
   - Do fling speed, scroll prediction and gesture velocity give the same answer as before for real device rates,
     with up to about 420 events a second inside the time window?
   - Is `keep_newest` correct at the boundary: oldest dropped first, order kept, no off-by-one against the time
     window?
   - Is replay still deterministic (it depends only on the steps)?
   - Does any reader assume the history covers the whole time window?
3. **Can the referee be trusted?**
   - Is the heap reading independent of the code under test (class 11)?
   - Is the 8 KB / 77 KB margin tight enough to catch a slow leak of about 24 B a step? Is it stable under load and
     allocator noise, or flaky?
   - Do the seeded rounds cover count changes and remounts?
   - Is the broken variant test-only, with no runtime cost in release?
4. **Did the change make anything worse?**
   - Look at per-step cost and allocation: is there an allocation or an O(n) shift in `keep_newest` on the hot path?
   - Is the "wheel 100 x30" timing change, 84.7 → 37.2 ms, explained by the old growing `retain`?
5. **Other failures in the module:** two `compositor_state::` failures were reported as unrelated: #1009 and a
   timing test that passes alone. Check that neither touches scroll steps.

## Rules
- Read-only. Write repro tests only in your own file: Codex uses `crates/gui/tests/poc_lhg_codex.rs`, Claude uses
  `crates/gui/tests/repro_lhg_claude.rs`. Delete them afterwards.
- No git writes, and nothing in /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=LIST-HEAP-GROWTH`. Run filtered tests only, never a full suite.
- An IMPORTANT finding needs a code path and a repro that was run. Without a run repro, it is PLAUSIBLE.
- Another engineer (L2F-ITEM-FIELDS: `style.rs`, `layout/engine`) may edit at the same time. Ignore those files.
- Verdict: PASS or FAIL, with findings.
