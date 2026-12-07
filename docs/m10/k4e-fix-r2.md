# [guard:K4e r2] K4e fix, round 2 (cap 3)

## Round-2 review results
- Kept Codex: findings 2, 3 and 4 FIXED; findings 1 and 5 CHANGED (a variant fails). Report: /tmp/m10/k4e-codex-r2.md.
- Kept Opus: I1 hidden root FIXED, P1 FIXED. Three cases NOT FIXED: the hidden child, the hidden scroller, and a nested hidden child. P2 CHANGED. Details are quoted below.
- Fresh Codex: FAIL, 5 findings. Report: /tmp/m10/k4e-codexh-r2.md; the exact fixture is at the end.

FIRST STEP: make every repro a permanent test and show it failing.

## Root cause
Round 1 made the evidence "kind + owning instance". Only a component's output ROOT carries an instance; its descendants record `(kind, None)`. So a descendant's identity does not depend on its parent's identity. A parked or adopted descendant is handed to any new node of the same kind at the same path, even when its parent is a different node (a new instance's root).

Several bookkeeping steps also still decide by path or by "visited this pass" instead of by holder:
- a layer under a hidden ancestor;
- partial reveal;
- the deferred segment.

## Principle to build (record it in ADR-0026 "As built")
Identity is inherited down the tree. A node corresponds to an old node only if:
- (a) its kind and instance evidence match, AND
- (b) its parent IS the old node's parent, the same NodeId, or for a layer root, the same declaring node.

Equivalently: when a parent gets a new id, every record below the old parent is invalid for the new parent's subtree. A parked or adopted entry is taken only by a node whose parent id equals the entry's holder. This one rule fixes Opus I1a/I1c/nested, Codex CHANGED 1 and fresh Codex 2. Implement it at the single adoption point, `take_id` and identity.rs `stands_for`, and not per site. Records whose holder was released become unreachable at once, in the `release_as` branch, not at `settle_ids`.

## Findings
1. **A replacement component's descendants inherit ids** (Opus I1a, I1c and the nested variant; kept Codex variant `parked_child_of_replaced_component`; fresh Codex 2 `replaced_owner`, all three modes; architectural). Fixed by the principle. The tests must also check the access action (`access.rs:162` returns None for the stale id) and the scroll offset (B's row at y = 0).
2. **Keyed deferred layers swap ids on reorder, and the cold check accepts it** (fresh Codex 1; architectural).
   - element.rs:925: the wrapper delegates its segment to its content only for component_key or place. An ordinary key falls through to Index, so both layers queue by position (patch.rs:1044, write.rs:263), and motion.rs:1789 has the same issue.
   - Fix: the deferred wrapper's segment is its content's key whenever the content has one, consistent with ordinary children.
   - Repros: `reorder_keyed_layers` and `cold_keyed_layers`.
3. **Partial reveal drops ids below a node that is still hidden** (fresh Codex 3; systemic).
   - identity.rs:146 flattens the descendant records into the adopt map. The inner hidden node adopts with an empty rest and its hidden build calls untake (patch.rs:181). `settle_ids` then frees the text. Panic retry (write.rs:70) has the same gap.
   - Fix: a node that is built hidden re-parks its own subtree's records, nested and keyed by holder, instead of dropping them.
   - Repros: `show_ancestor_while_inner_stays_hidden` and `panic_retry_hidden_ancestor`.
4. **A layer whose declaring ancestor is hidden loses its id** (kept Codex 5 variant `layer_under_temporarily_hidden_anchor`, fresh Codex 4 `layer_in_hidden_ancestor`; systemic).
   - The hidden ancestor returns early (patch.rs:240/542), so the layer is never queued, and write.rs:379-380 releases the unmatched layer root.
   - Fix: a layer's lifetime follows its declaration. A layer declared inside a parked subtree is parked with that subtree, held by the declaring node, and is not released. Its root is restored when the declaration is shown again.
5. **The cold check cannot see what live and cold agree on** (Opus P2 CHANGED, fresh Codex 1; architectural).
   - The cold build checks ids against the same rule, so a wrong rule is invisible to it.
   - Fix:
     - the cold build derives correspondence from its own tree using the principle above, with the parent chain plus the declared key for each segment;
     - it asserts that every live id carried in maps to a cold node at the same declared-key chain;
     - add a test-only fault that breaks (b), the parent-chain check, and confirm GUI_COLD_CHECK=1 catches it.
   - Also add an independent "key follows" assertion helper for tests: track the declared key across frames, without using the id map.
6. **Parking N hidden siblings is quadratic** (fresh Codex 5; perf).
   - identity.rs:244-253 scans every parked root for each new leaf.
   - Fix: index the parked entries by holder id.
   - Test: build 1k, 2k and 4k hidden leaves; cost must be linear (a counter, or a bounded allocation or step count, not wall time).

## Rules
- K4g (fix round 2) holds mailbox.rs, and its in-progress edits may break the build at times. Use a cached lib if blocked, or wait.
- Edit only with Edit/Write. No git writes. CARGO_BUILD_JOBS=4, one cargo command at a time.

## Checks
- fmt; clippy;
- gui lib, plain and with GUI_COLD_CHECK=1;
- fork suites, interaction, dumps, kept_closures;
- primitives; shadcn lib;
- bench, 30 pages;
- revert proofs for the principle (b), finding 2, finding 4, and the cold-check fault.
