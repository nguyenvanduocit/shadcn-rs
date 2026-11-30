# PRESENCE-EXIT r2: fix brief (orchestrator, 2026-11-30)

Round 1 reviews:
- Codex: FAIL, 2 IMPORTANT findings (`docs/m10/presence-exit-r1-codex.md`).
- Claude: FAIL, 1 IMPORTANT finding (`docs/m10/presence-exit-r1-claude.md`).

The two reviews share one root (class 4). This is an engine-lane task, cap 3, now in round 2.

Fix each item at its root. Give each fix a test that fails without the fix, and run it plain and with `GUI_COLD_CHECK=1`.

## 1. Teardown order must not depend on a listener (Codex 2 and Claude 1, class 4, architectural)

**Problem.**
- Today a leaving row that has a stage listener has its scopes split off and disposed after layout.
  - Code path: `finish_row` in `control.rs`, then `Leaving::end_before_layout` in `component.rs`, then `app.rs:1036`.
- Effects:
  - On a key change A→B, A's cleanup runs after B's mount.
  - Clearing rows reverses their cleanup order, including for rows that have no listener.

**Rule.** There is one disposal order, decided by the tree, whether or not a listener exists. Deliver the stage before that disposal, not by delaying the disposal.

There are two ways to do this:
- (a) Deliver `Exited` for an immediate exit synchronously at the point of disposal, through the same gate. The row is frozen-but-live at that moment.
- (b) Keep every leaving scope on the after-layout path, in tree order. Do this only if it keeps "A cleanup before B mounted" for a key change, which it likely does not.

Choose (a) unless you can show (b) preserves the order. Name the choice in the report. A listener that is disposed in the same pass still gets nothing (class 3).

**Tests.** Use Claude's four cases verbatim:
- `key_change(false)` and `key_change(true)` both give `["A cleanup","B mounted"]`;
- `rows_cleared(None)` and `rows_cleared(Some(1))` both give `["row 1 cleanup","row 0 cleanup"]`.

Also use Codex's sibling-order case.

## 2. A zero-duration `show` exit never delivers `Exited` (Codex 1)

Run Codex's check. A duration of 0 must behave like "nothing animates": `[Exiting, Exited]` in the same frame. Fix 1 should cover this path. Check it explicitly.

## 3. Generator (Claude NIT, class 11)

Extend the seeded model beyond `show`: add `dynamic_view` key changes and `each` insert, remove and reorder, with several owners. Also record cleanup order in the model, so a class-4 regression fails the referee. Show that a deliberately broken variant is caught, for example by reversing the disposal order.

## Rules

- Your claim is unchanged.
- `layout/patch.rs` is RELOCATE's. Your one line at :751 stays; ask me if you need more.
- RELOCATE is in round 2 on `layout/*`, `element.rs` and `access.rs`.
- Run only the tests you touched, plain and cold: `presence_exit`, `k4d_gate`, `dispatch_kinds`, `blocks presence`, `--lib component`. Then run `python3 tools/score.py --measure`.
- Do not commit. Add a "Round 2" section to `docs/m10/presence-exit-r1-report.md` and reply in a few lines.
