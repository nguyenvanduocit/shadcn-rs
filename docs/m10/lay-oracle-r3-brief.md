# LAY-ORACLE round 3: fix brief (engine lane, cap 3, final round)

The round 2 verify split.
- **Codex:** PASS (`docs/m10/lay-oracle-r2-codex.md`).
- **Claude:** FAIL. Issue 244 is fixed: the fixed tree passes 24 of 24 plain and cold. The seeded generator, though, still finds live ≠ cold through another mechanism.

This is the last round under the cap. Fix the root cause, and turn each hole into a generator step.

## 0. First, unblock API: the 17 deferred layout-engine types (D166/D167)

API's final snapshot waits on these.
- The gui helper's classification is in `docs/m10/api-r1-report.md`, section "Deferred layout-engine declarations" (~line 224). It covers Anchor, Offset, Place, Stats and the others.
- Apply D166, D167 and D168 to them:
  - (d) `pub(crate)`, or gated behind `testing`;
  - (c) closed value;
  - opaque;
  - (a) setters through gui's existing setter macro;
  - (b) `non_exhaustive`.
- Port their callers. Most are in the files you hold; ask me for any other path.
- Build the workspace, run `python3 tools/public_api.py` (compare mode; it should now report zero unclassified types apart from the stale snapshot), then message API agent 9bde14ec that the layout group is done. Do this before the bug work.

## 1. Issue 248 (new, IMPORTANT): a style edit on a child that stays absolute

Seed 212 step 17 of Claude's generator; seed 470 at 1,000 seeds.
- **Tree:** the root is a relative flex row at min-content width. The absolute leaf `root/1` stays absolute.
- **Edit:** width 60px → 50%, height auto → 40, overflow visible → hidden.
- **Result:** the in-flow siblings keep their old layout.

| Node | Live | Cold and Taffy |
|---|---|---|
| `root/0` | 60×146 | 43×146 |
| `root/0/0` | 48×50 | 31×70 |
| `root/2` | x 62, w 47 | x 45, w 62.3 |

It fails on a tree rebuilt fresh just before the edit, through both `settle` and `settle_child`.

Suspected path: `layout/engine/mod.rs` ~1367–1379. For a placed box whose placement style and position are unchanged, it returns `Change::Inner` after redoing only the placement.

Find the real dependency first. Why do the in-flow siblings change? Possibly the root's min-content size, an intrinsic contribution, or a percentage resolved against the containing block. Then fix the rule that decides "placement only", so that it reads every input the parent's in-flow pass reads. Taffy is the referee.

Classes 9 and 26. Red first: rebuild this case as a fixed test, and make sure it fails before you fix it.

**Generator hole.** Your `position_tests.rs` generator passed 400 seeds, so it lacks this step. Add edits on boxes that stay absolute, covering size (px, %, auto), overflow and inset, under a min-content or max-content root. Run 1,000 seeds or more, plain and cold. Show a broken variant (the old early return) fails it.

## 2. Issue 246: the identity referee pairs one id with two declarations

Codex verify, filed against API, now re-homed to you; see `docs/m10/lay-oracle-r2-codex.md` and the issue row.
- **Repro:** `SEED=10 ITERATIONS=1 cargo test -p gui --lib seeded_structural_edits_keep_every_declared_nodes_id` fails plain and cold.
- **What goes wrong:** after an earlier unkeyed child becomes a layer, referee B pairs `n8.4` at `Key(900002)/Index(4)` first with declaration `Index(4)`, then with `Index(2)`.
- **Path:** `layout/referee.rs` `Walk::below` takes the first deferred declaration that `laid_from` accepts, and that check has a fallback on physical index. A preceding `each` range shifts the static places.
- **It predates this round:** a reduced two-frame Scenario also fails on the pre-244 engine.

Decide whether the referee or the engine is wrong, and say which with evidence.
- If the referee is wrong: pairing must be one-to-one and must not use physical index when an `each` range shifts places. Show the referee still catches a real identity bug, using a broken engine variant.
- If the engine is wrong: fix the engine instead.

## Run

- The new fixed tests and the generator: 1,000 seeds or more, plain and with `GUI_COLD_CHECK=1`.
- `cargo test -p gui --lib layout`, plain and cold.
- The 5 oracle files.
- `score.py --measure`: the 117 counters are identical.
- `tools/check.sh`, if the tree is quiet; otherwise its parts directly.

Add a "Round 3" section to `docs/m10/lay-oracle-r1-report.md`. Don't commit.
