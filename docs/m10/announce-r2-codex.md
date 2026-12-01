# ANNOUNCE round 2 Codex verification

**PASS.** Both round-one findings are FIXED. The rebuilt public-API repros gave identical results plain and with `GUI_COLD_CHECK=1`.

1. **FIXED — speech after disposal.** Inside `Pipeline::read`, the repro disposed the current scope and called `announce("late", Live::Polite)` before leaving `scope.run`. It retained, relabelled and dropped the handle. Output was `late present=false, delta nodes at announce/label/drop=0/0/0`. The permanent `announcement_from_disposed_scope_is_inert` test covers the original full-tree failure. The temporary repro also checked all three deltas. In `access/announcement.rs`, the owner-disposed check returns an empty handle before accessing the queue.
2. **FIXED — same-priority burst order.** After connecting an AccessKit consumer, the repro retained eight polite announcements from one pipeline read. Each of eight consecutive updates produced exactly one live `node_added` callback. Output was `["message 0", "message 1", "message 2", "message 3", "message 4", "message 5", "message 6", "message 7"]`. The permanent `announcement_callbacks_keep_burst_order_without_a_new_frame` test covers the same callback boundary. This measurement ends at adapter input.

## Burst latency and ownership

`Sent::admit_next` admits one child across both regions and keeps the access wake set while another entry awaits delivery. With an active access connection, the UI loop in `window.rs` drains `next_access_delta` before deciding whether to request a frame. The eighth message arrived on update eight. The separate Burst 30 idle test drained 30 pending speech deltas, observed zero frame nodes visited on each, and found the next poll empty. The burst requested no redraw.

`Pipeline` holds the strong queue reference. Its window's `WindowWork` holds the weak reference in the per-world `WINDOW_WORK` registry in `focus.rs`. The separate process-wide speech map is gone. All 15 process-state tests and all three cell-field tests passed in each mode. Only the cell-field audit imports the shared source predicate. Under `all`, one test-only arm suffices to exclude the item. Under `any`, all arms must require a test build. Negation and unknown predicates remain visible. The predicate test exercised `all(test, debug_assertions)`, `not(test)` and `any(test, feature = "x")` with results true, false and false respectively.

## Snapshot sample

Inspected six diffs from the 60 changed snapshots. Both GUI dumps (`dumps__before` and `dumps__after_checking`) gained two Log nodes and changed from 19 to 21 nodes heard. GUI `layers__layers_open` and primitives `dates__calendar_a11y`, `overlays__toast_a11y` and `structure__tabs_a11y` each gained only the two Log nodes.

All nine permanent announcement tests and both temporary repros passed in each mode. Removed `crates/gui/tests/poc_announce_r2.rs` after verification.
