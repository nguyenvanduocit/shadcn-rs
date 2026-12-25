# T-429: HIT-SCALE
> Hit testing stays right under scale, queued presses and moving nodes.

- **priority**: low
- **effort**: M

## Criteria
- [ ] Hit testing stays right under scale, queued presses and moving nodes.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #912 (open, minor) · 2026-12-10 · orchestrator · from SCALE-HIT-FOLLOW · owner HIT-SCALE: Codex SCALE-HIT-FOLLOW r2 (repro run, class 26/stale frame): Placed::window_to_local/contains_window (and the older to_painted_window) invert the CURRENT layout frame, while dispatch and hit test use the presentation the input was stamped on. Press queued at (20,90) on a row at y=80, list scrolled 60 px and settled, then the queued press delivered: dispatch maps it to [20,90], Placed to [20,150] (old shown row y=80, current row y=20). A fresh press agrees. Pre-existing Placed contract, not introduced by this task; matters only for a press queued across a committed scroll. Fix idea: a Placed::window_to_local variant that takes the event's frame, or primitives read the event's mapped local coords instead. | 2026-12-26 triage: re-homed POST-RELEASE->HIT-SCALE; kept open, needs a run or a closer read to confirm
- #913 (open, minor) · 2026-12-10 · orchestrator · from HIT-AUDIT · owner HIT-SCALE: Splitter reach margins (MARGIN_FINE 5 px, MARGIN_COARSE 15 px) are applied in the handle's own layout space after Placed::window_to_local, so under a scale of 0.5 they are 2.5 window px; reka's are screen px. Pre-existing (the old path mapped the pointer into the group's space the same way); found while moving Family::reached onto window points. | 2026-12-26 triage: re-homed POST-RELEASE->HIT-SCALE; read in the code at a96aefa3, still there
- #914 (open, minor) · 2026-12-10 · orchestrator · from HIT-AUDIT · owner HIT-SCALE: primitives/hover.rs Grace::moved still shields a move over the laid trigger or content box from reading as an exit (now by doing nothing, not clearing). The polygon itself (area, exit_side, padded_exit) is built from Placement.anchor (painted enclosure) and Placement.bounds (laid box of a layer, not its painted shape): a card scaled up by its own transform is painted outside its bounds, so a pointer on its painted edge can read as outside the polygon until its hover clears the area. Not reproduced; scaled-down and turned-trigger cases are fixed and tested (hit_audit.rs). | 2026-12-26 triage: re-homed POST-RELEASE->HIT-SCALE; kept open, needs a run or a closer read to confirm
- #962 (open, long-term) · 2026-12-11 · orchestrator · from HIT-TABLE-INCREMENTAL · owner HIT-SCALE: Review r1 P3 (Codex) and Claude's placement note: HitIndex.placed is one Mutex<Placed> shared by every thread that hits a table (clip.rs HitIndex::spaces_at holds it through the space-tree query, cache hits included), so the UI and render threads can contend on it; and its frame ring keeps PLACEMENTS=2 frames, so threads that alternate between three or more frame keys of one table re-place every space on each hit. No stale or cross-window hit was found (the key names frame, commit, transforms buffer, len, scale; the index names its table by Weak). Measure contention and re-placement on a real window (two threads, wheel + hover) before changing it (e.g. per-thread placement over the shared index, or a read lock for cache hits). | 2026-12-26 triage: re-homed performance-dx-lead->HIT-SCALE; read in the code at a96aefa3, still there
- #965 (open, long-term) · 2026-12-11 · orchestrator · from HIT-TABLE-INCREMENTAL · owner HIT-SCALE: The tables' cold referee (paint.rs tables_differ) compares a moving node's destination recordings by count only (x.endpoints.len() == y.endpoints.len()), not by what each records, so a stale endpoint display (a box under a moving node changed, endpoints kept) would pass the cold check. Not reproduced: today a change under a moving node with endpoints walks the tables by another bail (paint::tests::a_resize_beside_a_moving_node_with_endpoints_is_patched, inner resize), and the r2 endpoint guard (TablesWork.ends_near) is a second line. Judging endpoints by content needs a cold record of the same deadline phases (shift, snap); input to the presence/motion generator. | 2026-12-26 triage: re-homed architect->HIT-SCALE; read in the code at a96aefa3, still there
