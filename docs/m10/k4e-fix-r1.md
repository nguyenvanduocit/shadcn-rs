# [guard:K4e r1] K4e fix, round 1 (cap 3)

Both reviews FAILED.
- Codex: /tmp/m10/k4e-codex-r1.md, 5 IMPORTANT findings. Its exact fixture is in the `<details>` section at the end of that file.
- Opus: 1 IMPORTANT finding, quoted below. It has the same root cause as Codex 1.

FIRST STEP: make every repro a permanent test, then show it failing. Use layout/tests.rs for the LayoutTree fixtures and component/tests.rs or an integration test for the component ones.

## Root cause shared by most findings
An id is handed out by PATH alone: through the `parked` map, the `adopt` entries rebuilt after a panic, and the motion holder. Visible reconciliation (`stands_for`, patch.rs:42) checks kind and owning instance. These paths do not. So a different node at the same path inherits the identity, along with its scroll, AccessKit id and focus. Separately, the bookkeeping that decides when an id is freed is also path-based (motion teardown, nested parking, layer roots), so ids are freed or kept wrongly.

Fix the class, not the sites:
- Every adoption, whether parked, adopt-after-panic or cold carrying, goes through ONE correspondence rule: the same rule `stands_for` uses (path + kind + owning instance + whatever else identity needs). Record that evidence with the id when it is parked or recorded for adoption.
- A mismatch means a new id, and the old one is freed or kept according to its own holder, not according to who now occupies the path.
- Freeing is decided by the identity's own holder (node, parked entry or motion ghost), never by "is the path occupied".

## Findings
1. **A replacement inherits a parked id** (Codex 1, Opus I1; architectural/systemic).
   - Path: `hide_as` → `release_as` parks by path (layout/mod.rs:1048-1061). `take_id` (:1110-1121) returns the parked id with no instance or kind check.
   - Repros:
     - Codex `different_component_while_hidden`, `replacement_at_parked_key`, `stale_access_action_after_parked_replacement` (access.rs:162 must return None);
     - Opus: a hidden child, a hidden root, and a hidden scroller whose scroll offset leaks to B (B's row must be at y = 0).
2. **A replacement after a panic inherits the id** (Codex 2, plus Opus P1).
   - Path: `forget` (write.rs:64-85) rebuilds adopt entries from paths alone, and `take_id` (:1126) consumes them with no check.
   - Repro Codex `panic_then_replacement`.
   - Opus P1: after a panic, the descendants of a hidden node lose their ids. The `adopt` route returns an empty `rest` (mod.rs:1124-1128), and `settle_ids` then frees them. Add a test where hidden-subtree ids survive a panic and retry.
3. **An animated node replaced without an exit keeps its id alive, and the id comes back** (Codex 3).
   - Path: patch.rs:1105-1113 releases the old child into motion parking (mod.rs:1051-1061). The replacement occupies the path, so motion.rs:1036 skips removing the old id, and mod.rs:1165 keeps it.
   - Repros `replace_animated_child` (holds_id(first) == false) and `stale_motion_id_returns`.
4. **Hiding an ancestor drops ids a descendant had already parked** (Codex 4).
   - Path: release recurses through the attached children only (mod.rs:1101). The descendant's parked entry loses its holder, and `settle_ids` (:1161-1176) frees it.
   - Repro `nested_hidden`: the child keeps n2.1. Control `remove_hidden_parent` must still free the ids.
5. **Window and deferred-layer roots lose their identity when hidden** (Codex 5).
   - write.rs:160 and :292 renew them with NO_SLOT. When hidden, patch.rs:96-99 does a plain release, which frees the id (mod.rs:1064-1068).
   - Repros `hidden_root`, `layer_root_hidden`.

## Plausible, also fix
- **The cold check cannot see identity mistakes** (Codex PLAUSIBLE + Opus P2, architectural). The cold tree adopts live ids by path (mod.rs:1182, :1378), so a wrong live assignment is copied into the cold frame.
  - Fix: the cold tree computes ids from its own correspondence, or carries the live ids keyed by the full correspondence evidence (instance + kind), not by path.
  - Then the cold check compares identity: two nodes are "the same" only if the live rule would also say so.
  - Prove it with a test where a deliberate wrong live adoption (a test-only fault) is caught by GUI_COLD_CHECK=1.
- **Exit ghost lookup reads a static segment as a vector index** (motion.rs:1743, :1788, :1806 vs element.rs:941). Write the scenario: an exit animation below an unkeyed sibling that follows a growing range. Fix it if it fails.
- **Slot exhaustion in release** (geometry.rs:269-273, :159). Past 2^30 slots the allocator can alias slot 0. Make exhaustion a hard error, or retire the allocator, in release as well.

## Rules
- Claims are unchanged. K4g (fix round 1) and K4d (just started; presence.rs and tests/k4d_presence.rs only) are running. Re-read shared files before editing.
- Two clippy errors are in your files: component/control/tests.rs:967 (needless clone) and interact.rs:4452 (raw thread_local!). Fix them.
- Edit only with Edit/Write. No git writes. CARGO_BUILD_JOBS=4, one cargo command at a time.

## Checks
- fmt;
- clippy --workspace --all-targets -D warnings;
- gui lib, plain and with GUI_COLD_CHECK=1;
- the fork suites, interaction, dumps, kept_closures;
- primitives and the shadcn lib;
- the bench (30 pages) compared with /tmp/m10/k4e-bench-after2.txt;
- revert proofs for the shared correspondence rule, and for findings 3, 4 and 5.
