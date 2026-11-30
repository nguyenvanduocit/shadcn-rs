# RELOCATE r2: fix brief (orchestrator, 2026-11-30)

Round 1 reviews:
- Codex: FAIL, with two IMPORTANT findings (`docs/m10/relocate-r1-codex.md`).
- Claude: PASS, with one plausible and two NITs (`docs/m10/relocate-r1-claude.md`).

This is engine lane, cap 3, round 2. Fix at the root. Give each fix a test that fails without it, and run every test plain and with `GUI_COLD_CHECK=1`.

## 1. A deferred panel nested directly in an InFlow wrapper is dropped on the first frame (Codex, class 7)

Reproduce with Codex's check from the review file. Find where the first-frame child partition or projection handles a `Deferred` whose in-flow content is itself a `Deferred`. Fix it the same way for every nesting depth.

Add tests:
- the Codex case;
- InFlow inside InFlow;
- a layer inside InFlow inside a layer.

Each test asserts the frame's layers and nodes against a cold build from the first frame on.

## 2. One flip rewrites every preceding sibling (Codex, class 13)

With the last panel flipping, frame-node writes go from 6 to 66 when the sibling count goes from 4 to 64, in both directions.

The rule: a flip changes only the moved node's membership and the geometry that really changed. The parent's slot list and the unchanged siblings' frame entries are not rewritten. Writes stay constant in N.

Find which path rebuilds the sibling run; likely candidates are `patch_children` and `project_children` in `patch.rs`, and the frame write in `write.rs`. Make the flip an in-place membership change.

Add tests:
- frame-node writes are equal at N = 4, 64 and 1,024 siblings, for lift and for dock;
- a `RELOCATE-MEASURE` case that carries the write count.

If the harness line in `tools/measures.txt` must change, tell me.

## 3. Generator drives the tracked binding (Claude, plausible)

The flip edit (`layout/referee/tests.rs:241`) only switches a fixed `deferred(InFlow | At)` by re-render. Add an edit that flips a per-layer signal read by `deferred_at`, so the tracked path is covered.

Show that a deliberately broken variant is caught. For example, an untracked mode read must fail the referee.

## Rules

- Your claim is unchanged.
- PRESENCE-EXIT is in review and owns `component.rs`, `control.rs`, `presence.rs`, `motion.rs`, `app.rs` and `turn.rs`. Do not touch them.
- Run only what you touched, plain and cold. Then run `python3 tools/score.py --measure`.
- Do not commit.
- Add a "Round 2" section to `docs/m10/relocate-r1-report.md`, then reply in a few lines.
