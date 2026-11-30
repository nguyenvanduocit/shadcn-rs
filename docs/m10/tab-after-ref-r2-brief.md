# TAB-AFTER-REF r2: fix brief (orchestrator, 2026-11-30)

Round 1 failed both reviews:
- Codex (`docs/m10/tab-after-ref-r1-codex.md`): 2 IMPORTANT;
- Claude (`docs/m10/tab-after-ref-r1-claude.md`): 1 IMPORTANT, the same as Codex's item 1.

This is an engine-lane task, cap 3, now in round 2. Fix each item at the root, and give each fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. A reversed group places an external panel by its declarer (Codex 1 and Claude 1; classes 4 and 7)

**Code path.** `tab_order_in` splices the layer after its resolved target. `reverse_children` and `child_holding` (`focus.rs:1385-1412`) then group layer stops by `stack.owners`, the declarer. The panel splits or moves with the wrong child.

**Root cause.** Two places decide which node a layer's stops belong to.

**Fix.** Have exactly one: the resolved Tab parent, the target after D137 checks and D138 cycle-breaking, used both by the splice and by group reversal.

**Tests.**
- Codex's `shift_tab_enters_external_panel_in_a_reversed_group`.
- Claude's forward-Tab repro: the expected order from x2 is x2, panel, x1, owner.
- Both directions.

**Generator.** Add `tab_children_reversed` containers to the seeded generator, with the referee computing the expected order independently.

## 2. Target validation costs quadratic work (Codex 2, class 13)

**Code path.**
- Each targeting layer calls `is_below` (`focus.rs:1338`), which walks the carrier's ancestors (`frame.rs:666`).
- Then the splice loop (`focus.rs:1377`) scans every placement at each visited node.

**Measured.** Visits went from 288 to 1,088 when the layer count doubled from 32 to 64.

**Fix.** Make the per-Tab-order build near-linear in (layers + stops):
- answer "inside its own layer" and "below the modal floor" from per-node layer membership or the floor index, which the frame already knows (O(1) per target), not an ancestor walk;
- index placements by target node, not scan them.

**Test.** Count visits in the live builder and assert they are near-linear at 32/64/128 layers with a deep shared carrier.

## NITs from Claude

- Strengthen `late_carrier_and_replacement_while_the_previous_carrier_leaves` with a focus stop between the leaving and live carriers.
- Add a closure-based `tab_after` case to `layers_alloc`.

## Rules

- Run only what you touched, plain and cold:
  - `tab_after`, `layers`, `layers_alloc`, `focus_chain`;
  - issue 184's acceptance test.
- Then run `python3 tools/score.py --measure`.
- Keep the `layout/mod.rs` hunks limited to the three sites.
- Don't commit.
- Add a "Round 2" section to the report, then reply.
