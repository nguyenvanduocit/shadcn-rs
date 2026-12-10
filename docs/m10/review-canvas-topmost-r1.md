You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-CANVAS-TOPMOST. Build only what you need. Never write to /tmp. Other agents are editing these areas right now: crates/gui/src/profile, crates/gui/src/engine/turn.rs, crates/gui/src/component.rs (TIMER-SPAN), crates/gui/src/clock.rs, crates/gui/src/profile/pool.rs, crates/gui-telemetry (SLEEP-EPOCH), crates/gui/src/text (TEXT-CUT-CLUSTER), crates/gui/src/{interact.rs,focus.rs,element.rs,layout/*} (POINTER-SCOPE), crates/gui/src/{app.rs,compositor,list,scroll.rs,testing*} (STEADY-INSTR). The gui crate may briefly fail to compile because of their half-done edits: wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step.
2. A repro test, in full, with inputs, expected and actual result.
3. A run of that repro with the output pasted. Canvas internals are crate-private, so a repro will usually be a unit test: you may add it temporarily at the END of crates/gui/src/canvas/tests.rs inside a clearly marked block `// REVIEW-REPRO <tag> BEGIN ... END`, run only it (`cargo test -p gui --lib canvas::tests::<name>`), paste the output, and REMOVE exactly that block with Edit before you finish (the engineer's code in that file must be left byte-identical). Or use one file `crates/gui/tests/repro_<tag>.rs` for public-API repros, deleted at the end. Touch nothing else.
A finding without a repro is at most PLAUSIBLE. Performance findings need a measured number (counter). Drop findings whose repro does not reproduce.

SCOPE. This task's original scope is: a canvas hit finds the topmost object best-first by a max rank kept per tree node and stops at the first object the caller's pick accepts (O(log n) candidates for a stacked world), and tests the object's painted f64 shape (fill winding, stroke distance within half width + slop, caps), not its box (failure class 26). Design input: docs/research-2026-12-10-gpui-bounds-tree.md task T5; docs/research-2026-12-10-canvas-topmost.md; decision D334. Issue 920 (plot hover radius under scale) was reproduced red and moved to a separate task: not this round's. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE: ordinary wrong app code (a pick closure that panics, edits the world, re-enters) is in scope; code built to defeat the engine is not.

CLASS. Tag every finding: systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism, or flip a discrete outcome — a hit target flipping IS a discrete outcome.

Review CANVAS-TOPMOST round 1 (first review). Files: crates/gui/src/canvas/aabb.rs, crates/gui/src/canvas/mod.rs, crates/gui/src/canvas/tests.rs, crates/gui/src/chunk/plot.rs (only the ignored test for issue 920), docs/research-2026-12-10-canvas-topmost.md (see `git diff`).

Claims (from the engineer):
1. AabbTree::tops gives each node the greatest rank under it, kept as a separate vector on Base (a raise never clones the shared tree copy); rebuilt in WorldState::restructured on every rerank (raise or non-top insert) and every fold (both already O(objects)). Top inserts and moves stay in the existing `fresh` list.
2. Descending::next_over opens only nodes whose rank is above the best candidate from the fresh and lifted lists. WorldSnapshot::topmost merges the three sorted runs and stops at the first object that `takes` and `pick` accept. World::hit_where boxes `pick` and forwards it.
3. Placed::takes / PathBody::takes on the f64 source: fills by the drawn path's fill rule or within slop of an edge; strokes by distance within half width + slop, round joins, butt/square/round caps; curves flattened only near the point; text by its box. Documented gaps: miter tip past the round join not hit; dash gaps hit; LOD box (< 4 px) objects hit by shape.
4. Tests red then green (plain and GUI_COLD_CHECK=1, 7/7): a_hit_takes_the_painted_shape_not_its_box (red before), the_shape_test_follows_winding_and_caps, a_hit_in_a_million_stacked_objects_examines_about_log_n (red before; 1,000,000 → 44 examined, bound 76), a_hit_survives_a_pick_that_edits_the_world_and_odd_numbers (guard). Ten refused tops: 402 examined; after a raise: 2.
5. Generator snapshots_find_what_a_scan_finds_through_edits: diagonal strokes (3 caps), curved fills, 4 hit queries per step over 3,000 steps, some with a pick filter; referee scans every object in z-key order with the shared shape test, no tree/rank/fresh/live merge; checks stored tops each step. Broken variants: tops not rebuilt after a raise → caught at step 2438; not rebuilt on fold → caught at step 1829.

Look for:
- Failure classes in docs/failure-classes.md this touches; say which you probed (at least 26 hit the painted shape, 13 scale/no per-item work, 2 re-entry from pick, 5 odd numbers NaN/inf/huge coords, determinism live vs snapshot vs cold).
- The referee shares the shape test (`takes`) with the live path: a bug inside `takes` is invisible to the generator. Probe `takes` independently (hand-computed points, degenerate paths: zero-length stroke, zero-area fill, self-intersecting even-odd vs nonzero, huge coords, NaN, zero/negative width, slop 0, transforms on placed objects if any).
- Stale `tops` paths: any mutation that changes rank or position without going through restructured/fold (move of a non-fresh object, remove, z change, lift/unlift, snapshot taken mid-edit). Is a snapshot's tops consistent with its tree copy?
- Cost: restructured now rebuilds tops on every raise — is a raise in a 1M world now O(n) where it was O(1) or O(log n) before? Measure it. Any allocation per hit (boxing pick per call)?
- Does pick being called fewer times change user-visible behaviour (pick with side effects; order of calls)?
- Whether each test would still pass with the fix removed.
- Any new fn generic over a closure in gui: does it erase at the edge (D262, D269)?

You may run: `SHADCN_RS_AGENT=REVIEW-CANVAS-TOPMOST cargo test -p gui --lib canvas::` (filtered to canvas), the same with GUI_COLD_CHECK=1, and your repro. No full suites.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path, repro code, repro output. Confirm your repro block/file is removed. Be concise.
