You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library with crates gui ← primitives ← shadcn. You are reviewing the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean, or create extra target dirs.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-HIT-INDEX-GEN-<you>, where <you> is codex or claude.
- Never write to /tmp. Never run a full suite.
- Other agents are editing crates/gui/src/canvas, gpu/path*, text and interact.rs right now. Ignore their diffs.

EVIDENCE. Every IMPORTANT finding needs:
1. The code path, as file:line.
2. A repro test in full.
3. Its run output, pasted.

clip.rs internals are crate-private, so a repro is usually a unit test. You may add it temporarily at the END of crates/gui/src/clip/index_gen.rs, inside a marked block `// REVIEW-REPRO <tag> BEGIN ... END`, run only that test, and REMOVE that block with Edit before you finish. Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task HIT-INDEX-GEN. Decision D334 (docs/decisions.tsv); design: docs/research-2026-12-10-gpui-bounds-tree.md §T1 (line ~276). The task builds a seeded generator of raw hit tables (random rects with negative, zero, NaN, infinite, -0 and 1e7-scale coordinates; transforms with scale 0, flips, rotations and nested chains; clips; slop). Its referee is the plain table walk with `takes`, independent of the tree. It adds invariants: `RNode::top` equals the subtree max, and node bounds cover their children. A broken variant must be caught. Acceptance: 1,000 seeds × 500 points, red on the broken variant, also run with GUI_COLD_CHECK=1.

The generator found two real bugs, and both are fixed in this task:
- `clip::coverage` (clip.rs ~:32) panicked on a NaN or -inf clip edge through f32::clamp. The fix is a `kept_box` helper; a clip with a non-finite edge now covers nothing.
- The index missed boxes more than about 2^17 px into their space, because of the fixed 0.01 SLACK. The fix widens by `ROUNDING = 8·f32::EPSILON` relative to the coordinates, in `HitIndex::build` and `hit_place`, through a `Probe` built by the callers.

Files: crates/gui/src/clip.rs and crates/gui/src/clip/index_gen.rs (new). See `git diff crates/gui/src/clip.rs`.

IMPORTANT means a real bug inside that scope:
- a hit the index gives differently from the table walk;
- a panic on odd numbers;
- a referee that shares the code it judges;
- a generator that cannot reach a class it claims;
- a fix that changes a correct hit elsewhere (wider rounding that hits a box the walk rejects, or that changes which of two stacked boxes wins);
- a hit-path cost rise.

Report problems outside the scope as OUT-OF-SCOPE, one line each. Minor problems are NIT. Verdict: PASS when there is no IMPORTANT finding.

Engineer's claims:
1. Generator: 1,000 seeds × 600 points (600,000 compared, 97,136 hit a box), with no mismatch, panic or tree fault, plain and with GUI_COLD_CHECK=1.
2. Broken variant: the broken index misses 607 of 120,000 points, and the tree-invariant check names the bad `top` nodes.
3. Both regression tests are red with their fix reverted and green with it restored. Each test is independent of the other fix.
4. The 36 existing `clip::` tests, the index and hit-cost tests, and gpu/clips.rs `a_walk_keeps_each_pixel_as_the_whole_chain_does` all pass.
5. `tools/check.sh` on the two files passes (docs/m10/hit-index-gen-check.log). The edgescan was fixed by having callers build the `Probe`.

Look for:
- Is the referee truly independent? Does it call `takes`, `coverage` or `kept_box` from the live path, and would a bug there be invisible? Probe those by hand-computed cases.
- Does the relative ROUNDING widen hits near 0 or at -0? Can it make the index return a box the walk rejects, or flip the winner between two boxes that touch?
- Does `kept_box` silently change a value? AGENTS.md: library code cannot silently change a value. Is "covers nothing" the right meaning for a NaN edge (a fault vs a skip)?
- Coverage of the claimed odd numbers: NaN, ±inf, -0, 1e7, scale 0, flips, rotations, nested chains, slop. Is each actually generated, with counts?
- Cost: does `Probe` or the per-caller build add work or allocation per hit or per move?
- Failure classes in docs/failure-classes.md: say which you probed (at least 26, 5 for odd numbers, 11 for referee independence, 13).

You may run filtered `cargo test -p gui --lib clip::` (plain and with GUI_COLD_CHECK=1) and your repro.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and repro output. Confirm your repro block is removed. Be concise. Write the report to docs/m10/review-hit-index-gen-r1-<you>.md as well.
