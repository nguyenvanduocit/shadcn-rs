# RELOCATE r1 review (claude)

Verdict: PASS. No IMPORTANT findings.

## Runs (plain and GUI_COLD_CHECK=1, all green)
- `--test relocate --test components --test k4green_identity`: 3 + 20 + 8 passed in both modes.
- `--lib layout::referee`: 11 passed, 1 ignored (known K4GREEN red, pre-existing), in both modes.
- Check test `crates/gui/tests/qa_relocate_claude.rs`, 6 probes, all passed plain and cold:
  1. A middle column slot that starts floating, then docks, floats and docks again. The panel sits at y=10 and the next sibling at y=30. The panel is not appended last.
  2. Escape on a floating layer fires dismiss once. After 5 flips, Escape on the docked panel fires nothing. Tab from inside the docked panel reaches the outer focusable, so no trap is left. The layer root `NodeId` is the same on every float.
  3. Flips while a hidden ancestor hides the panel, including flipping to a layer while hidden and unhiding. Layer counts are 0/0/1/0/0/0/1, and there is never a duplicate panel node.
  4. A bound mode panics while docked. The panic is surfaced once, the panel stays docked and sibling geometry is unchanged. Recovery plus a flip lifts it, and the sibling reflows to y=0.
  5. Two bound siblings flip independently, and the geometry of `mid` and `end` is right in all 5 combinations.
  6. Keyed `each` reorder with one docked item and one floating item. Node ids, layer counts and the next sibling's y are right. Setups and unmounts are unchanged.
- The check test file is deleted.

## Plausible (not run as failing)
- Generator coverage (minor). Edit 14 in `layout/referee/tests.rs:241` flips only a fixed `deferred(InFlow | At)` through a re-render. The tracked `deferred_at` binding path is never fuzzed: `project_children` → `PositionBinding::evaluate`, at `patch.rs` in the new `project_children`, plus `binding_root` reset. Class 10/8 on that path rests on the hand-written tests only. Suggest a generator edit that holds a `Signal<bool>` per layer node and flips it with no rebuild.
- Referee pairing (minor, class 11 adjacent). At `layout/referee.rs:192`, a bound or `InFlow` `Deferred` kid may pair with an in-flow frame child, and any `Deferred` may pair with a layer root (`:207`). Neither check reads the mode, so the identity walk does not detect content in the wrong home. The cold build still judges geometry and layers independently, so this is not a shared live path.

## Nit
- `walk` (`patch.rs:662`) sends any parent with a `deferred_at` child, including every ordinary popover, through `patch_children` + `project_children` on each walk. That is O(children) work, which the plain walk also does. Measured counts stay at zero, and I took no timing.
- An unkeyed docked deferred whose segment changes gets a fresh `HeldLayer` (`match_layers`, `patch.rs:539-565`), so the node is rebuilt. Segments are stable in run-once (ranges keep a static place), so this happens only on the legacy path: bridge, K8.

## Out-of-scope
None filed.

## Classes probed
1 (panic in a bound mode), 7 (component root, each, hidden ancestor, sibling deferreds), 8 (node id, layer root id, focus, dismiss), 10 (mode as a tracked read in both directions), 11 (referee independence, by reading the code), 13 (counts only: setups and unmounts zero across reorder and flips). No new class proposed.
