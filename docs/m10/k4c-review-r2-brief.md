# [guard:K4c r2] Review brief: K4c round 2

Rules, claims and hunt areas are the same as in /tmp/m10/k4c-review-r1-brief.md; read it first. Repro files go in crates/gui/tests/repro_k4c2_<you>.rs, deleted afterwards. The gui crate may fail to compile at times because K4e (NodeId) and K4g (signatures) have work in progress. If so, compile against a cached lib, as round 1 did, and say so.

## What round 1 changed, as claimed (see /tmp/m10/k4c-fix-r1.md for the brief)
- Pin inputs live in list/virtual_list/pins.rs: the focus row, the active row, around-focus and prefetch. The fields are private, and the setters bump the list version through `poke` (virtual_list.rs:1269), except during render.
- The "taken" plan is kept by a number (`keep_plan`, windowed.rs:203). `forget_built` (virtual_list.rs:394) clears it, so an equal plan is taken in again. The fork copy carries its own taken plan.
- Referee: `check_pins` (virtual_list.rs:2321), debug only, recomputes the pins with `pin_rows` (:1039) at a settled layout. A test shows it catches a write that skips the setter.
- `splice` moves the focused row along with the data (:2018).
- Focus is resolved by position among the children (`row_of_child`, :1067), not by key.
- A whole-source duplicate scan runs in debug builds (`check_keys`, windowed.rs:163), once per row count or splice/reorder, capped at 2^20 rows. The cap is pending architect decision D031.
- New tests are in list/virtual_list/windowed/tests.rs:623-762.
- Known and filed (minor, M11): once a duplicate-key row is pinned alone, `each` maps it to the first occurrence.
