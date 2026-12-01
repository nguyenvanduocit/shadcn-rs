# LAY-ORACLE round 2 verification

**Issue 244 — FIXED.** The fixed-tree test switches Static → Absolute → Static → Absolute under Block and Grid, through bulk and indexed settle. Both runs passed, plain and with `GUI_COLD_CHECK=1`. The expected root switches between 300 × 40 and 40 × 20. The generator passed 400 seeds × 12 edits in each mode. After each edit it compares every node’s layout and child count with a fresh GUI tree built from the model.

**Negative control — FIXED.** I compiled the two permanent tests against the archived pre-fix engine, with only the import paths adapted. The fixed tree failed on Block’s first bulk Static → Absolute transition. The generator failed at seed 3, step 7, reproducing the engineer’s reported result for the old comparison. The engineer separately tested a single-site mutation. My run used the pre-fix library and its original seeded RNG.

**Membership sweep — FIXED.** I checked all six rows of the sweep against the engine. In `engine/mod.rs`, `recount` establishes each box’s own membership, and `subtree_has_positioned` combines it with the positioned child-subtree count. Both settle entry points capture the previous aggregate before accounting children. A box’s own switch clears its placement, requests repositioning and sets a flag that its immediate parent consumes in `account_child`. Bulk settle combines those flags across slots. Indexed settle reads the edited slot alone. Both pass the flag as a content change to `finish_settle`, which drops the parent’s item memos. The boundary checks need the aggregate because a descendant can escape. Grid tests both direct position and the subtree condition. The remaining `oof` variables in typed and stack layout carry candidate geometry.

**Issue 240 and the coverage NIT — FIXED.** All five oracle files include the shared positioned-edit test. Per target, it exercises 120 seeds under serial, parallel and reverse schedules. It checks widths 100 and 48, then changes the positioned leaf’s text and compares against freshly built Taffy output.

**Issue 235 and the allocation NIT — FIXED for the specified depth.** The 120-level stack regression passed in the layout library run. In `patch_unplaced_layers`, the recursive call borrows `held.node.as_mut()` in the existing vector. The old `take_for_layer_patch` allocation is gone. The engineer measured 20 → 19 allocations in each reveal order. I verified the removed allocation in source. The 1,000-level debug limit from round one remains outside the acceptance workload.

**Counters and pass-accessor visibility — FIXED.** I compared the recorded layout rows by (case, counter) against the 18:32 baseline. Both 21:21 and 21:31 had exactly the same 117 keys and values. `Node::passes`, `NodeCache::passes` and the `engine::Passes` re-export all have `cfg(any(test, feature = "testing"))`.

**Local reruns.** The original fixed-tree repro passed 24/24 combinations each way, including max-content and definite width, with and without the inner absolute child. All five oracle executables passed plain and cold, 25 tests in each mode.

**Structural identity referee — NOT FIXED, filed as issue 246 against API.** The layout library ran 181 tests in each mode. Both runs had 179 passes, one failure and one existing ignore. I reproduced the one failure with `SEED=10 ITERATIONS=1` and the `seeded_structural_edits_keep_every_declared_nodes_id` filter. After an earlier unkeyed child becomes a layer, referee B pairs ID `n8.4` at `Key(900002)/Index(4)` first with declaration `Index(4)`, then with `Index(2)`.

The concurrent RNG edit changes the sequence of edits generated at seed 10. The pre-round-two unit binary passes its original seed 10. I also exercised the index collision in a two-frame Scenario against the archived pre-fix engine. A three-row `each` precedes a keyed box, an unkeyed child switching from InFlow to At, a second keyed box and an existing unkeyed At layer. The pre-fix referee fails check A at the same physical index 4 and declaration index 2. In the unchanged `Walk::below`, `laid_from` accepts a physical-index match when pairing layer roots, and the first matching declaration wins. The reduced case and the full seed trip different identity assertions. Both show the index collision, and the reduced case needs neither a hidden-layer patch nor a CSS position switch.

**Default build.** The engineer recorded a warning-free `cargo build --locked -p gui`. My repeat waited on the shared Cargo lock. I compiled the current GUI library directly with default features and all 27 direct dependencies from Cargo’s default-build fingerprint. It completed with zero diagnostics. I canceled my queued Cargo repeat after that compile and removed the temporary binaries.

The verdict covers the LAY-ORACLE round-two fixes. Issue 246 remains open for the shared checkout.

PASS
