# TAB-AFTER-REF round 1

Deferred layers accept a fixed or bound invoker NodeRef. The layout pass tracks the read on the retained layer root and publishes the requested name into the frame. Sequential focus resolves it against the frame's live carrier index on each walk. An absent target, a missing carrier, a carrier inside the same surface and a carrier below the modal floor all use the declarer's subtree.

The shared edits to `layout/mod.rs` are the `Extra::tab_binding` field, its initialization in `Extra::new`, and the held Tab target in `LayoutTree::held_values`. The cold builder reuses a failed binding's last successful read. TAB-AFTER-REF made no edits to `layout/patch.rs`.

The new failure-class scenarios went red at the old API boundary (four E0308 errors for NodeRef values and closures). They exercise panic and recovery, a signal write, value followed by closure, late attachment, replacement during a painted exit, the four fallbacks and stable layer identity across edits.

The seeded input test rebuilds expected order from the two current carriers and the selected target after each of 48 edits, then checks all four forward Tab transitions. A temporary mutation reused the previous carrier index while the requested name was unchanged. Running the generator with that mutation failed its actual-focus assertion. The mutation was removed and the same seed passed plain and cold.

Issue 184's primitives navigation test passed both plain and with `GUI_COLD_CHECK=1` after PORT-menu migrated both callers.

The mutual-sibling repro then failed with a missing focus stop. The architect recorded D138. The focus walk now contracts permanent declarer edges in a local disjoint-set forest, drops the entire cyclic suffix of requested edges, and continues along the new owner links. Requests leading into a cycle survive. The forest uses union by size and path compression, with amortized O(L α(L)) cycle work and O(L) space, as approved by the orchestrator. It is built only for a Tab-order walk with a forward layer dependency.

The cycle scenarios exercise all 36 pairs of declaration and opening permutations of three siblings, both setter forms, a fourth incoming layer, and generated target graphs. An independent referee repeatedly removes cyclic requests. A 16-deep declaration chain exercises a second cycle exposed by removal of the first. A temporary mutation kept the lowest-stack member's request in each multi-member cycle. The permutation test failed its actual-focus check. The mutation was removed.

Final focused verification passed for all eight `tab_after` tests, all twelve `layers` tests and the issue 184 primitives repro in each mode. Clippy passed for the GUI library and both touched test targets with warnings denied.

The permutation scenario also passed plain and cold with four independent signals written in forward and reverse order. The `layers_alloc` harness passed its zero-byte assertions for hover and a steady frame with an open layer.

The final shared-tree scoreboard completed all harness commands and recorded 44 cases. It exited 1 for one measurement, `overlay/dialog-open` bindings rising from 8 to 12. D139 accepts 12 for the completed overlay port. No other measurement regressed. Earlier attempts recorded 23 and 33 cases with incomplete harness runs.

## Round 2

The reversed-group repro failed on Shift+Tab. Round 1 spliced a layer using its resolved invoker, then regrouped the resulting stops using the declarer. The revised builder walks a single Tab tree. It links physical children in their requested direction and appends each layer root to the parent selected by D137/D138. Reversing a group keeps its descendants and their targeted layers together. Physical ancestry still controls untabbability.

The live builder's deep-carrier repro counted 1,376, 5,312 and 20,864 visits at 32, 64 and 128 layers before the fix. Declaration subtree intervals now answer descendant queries in constant time per target after linear preprocessing. Direct child and sibling links replace the placement scan at each node. The same fixture counted 321, 641 and 1,281 visits after the fix, including union-find probes.

The two review fixtures check forward and reverse traversal. The seeded carrier generator varies group reversal independently of target selection and carrier movement. The exit scenario now places a focus stop between the outgoing carrier and its replacement, and the allocation harness exercises a closure-bound Tab target.

The original open-layer hover and steady-frame allocation assertions still measure zero bytes. With a mounted deferred surface, fixed and bound targets both measured 256 UI-thread bytes per steady frame. The closure ran during mounting and had zero reads in the measured frame. The paired test guards its zero incremental allocation cost. Issue 189 records the shared deferred-layout cost for RELEASE.

Plain and cold runs passed all 32 tests in `tab_after`, `layers`, `layers_alloc` and `focus_chain`, the live-builder scaling test, and issue 184's navigation repro. Focused Clippy and formatting checks passed. Round 2 made no additional edits to `layout/mod.rs`.

`python3 tools/score.py --measure` exited 0 with 45 measured cases, zero regressions and zero failed commands.
