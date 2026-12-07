# [guard:K4e r2] Review brief: K4e round 2

Same rules, claims and hunt list as /tmp/m10/k4e-review-r1-brief.md; read it first. Put repro files in crates/gui/tests/repro_k4e2_<you>.rs and delete them afterwards. If gui does not compile because of K4g's in-progress mailbox edits, use a cached lib and say so.

## Round-1 changes, as claimed (fix brief: /tmp/m10/k4e-fix-r1.md)
- **One correspondence rule** in the new file layout/identity.rs: same element kind, made by the same component instance. Each id is stored with this evidence, apart from the node, so the record survives a node dropped by a panicked pass.
  - The rule covers parked ids (hidden subtrees), adoption after a panic, and ids carried into the cold tree.
  - When the evidence does not match, the node gets a new id.
- **Holders:** each waiting id is freed by its own holder, never by whoever now occupies its path:
  - a hidden child is held by its parent;
  - a hidden window or layer root is held by its own declaration (`renew_layer` in patch.rs now hides instead of releasing);
  - a node playing an exit is held by motion, which is now told by id, not by path, that a node left.
- **Nested parking:** when a subtree is hidden, it carries along the entries its own nodes had already parked.
- **Panic recovery:** `forget` adopts from the stored records and leaves parked entries alone.
- **Cold check:** a test-only fault makes the live tree reuse ids by path alone, and GUI_COLD_CHECK catches it.
- **motion.rs:** finds a child by its own segment, and treats a static place like a key (exit ghost lookup).
- **geometry::fresh_slot:** aborts in release, too, once the slot space is exhausted.
- **Tests:** new ones in layout/tests.rs, plus `a_leaving_node_below_a_static_place_is_put_back_there_as_the_range_grows` in component/control/tests.rs.
- **ADR-0026:** the "As built (K4e)" section is updated.
