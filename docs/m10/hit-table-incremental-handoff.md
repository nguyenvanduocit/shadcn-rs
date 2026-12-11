# HIT-TABLE-INCREMENTAL handoff (D341, engine lane, r1)

Spec: docs/research-2026-12-10-gpui-bounds-tree.md (g) and (h) T3. Research note:
docs/research-2026-12-11-hit-table-incremental.md. Issues 918, 956, 957, 958.

## Diagnosis (before)

- 956 zoom anim: the walk changes one `MovingNode` (its sampled transform). Trigger: `node.moving.is_some()`.
- 957 list wheel/scroll ui: window unchanged; the only changed hit is the scrollbar thumb (a laid-out node,
  rect.y moves ~3e-5 px a scroll); the scroller entry changes too. Triggers: the visited scroll container and the
  thumb's `hit_changed`.
- 958: `HitIndex::of` caches per thread (clip.rs HIT_INDEX).

## Red tests (shown failing on the unchanged tree)

- `paint::tests::the_cold_referee_rejects_a_broken_hit_scroll_moving_or_text_table`: "a hit shifted" not caught.
- `paint::tests::a_box_resized_alone_is_hit_where_it_is_painted_without_a_walk`: walks 1, expected 0.
- `clip::tests::one_table_hit_from_two_threads_is_indexed_once`: built 1 here and 1 there.
- `clip::tests::two_windows_hit_from_two_threads_each_use_their_own_index`: built 2 here and 6 there.
- `hit_table_measure` (3 tests): list wheel ui 10/10, zoom anim 10 walks, layout-anim 10/10.

## Design (built)

1. clip.rs: `HitIndex` carries its table (weak), spaces by `Arc`, `space_of`; `HitIndex::rebuilt(kept, hits,
   changed)` rebuilds only spaces whose members or bounds changed; equals a fresh `build`. No per-thread cache:
   `HitView::of` takes the presented frame's `hit_index` when it indexes that frame's table, else builds fresh.
2. compositor/mod.rs: `Compositing::hit_index`, `Commit::hit_index`, `Presented::hit_index`, carried with `hits`.
3. paint.rs: `patch_tables` over the nodes a record visited; falls back to the walk for routing changes.
   `scene_differs` compares the hit, scroll, moving and text tables by value (the cold referee).

## Status

- [x] research note, red tests
- [x] clip.rs index (`rebuilt`: `patched` per dirty space, else `regrouped` sharing bit-equal spaces)
- [x] compositor plumbing
- [x] paint patch (`entry` is the one rule for walk and patch; `gather_patch` bails to the walk on any
      appearance, disappearance or routing change)
- [x] generator edit sequences + broken variant (index_gen: 3600 steps, 1317 patched; broken: 543 unequal)
- [x] HIT-MEASURE after (release and debug cold alike): list wheel ui 0/0 (spaces 10), list scroll ui 0/0
      (spaces 10), zoom anim 0/0, layout-anim 0 walks, 10 builds = 10 spaces (its page is one space).
      New recorded case `list window ui` (window shifts each step): 10 walks, 10 builds, 20 spaces.
- [x] cold referee narrowed: a scroller's `recorded` range and extents (`max`, `start`, `end`) are history
      (re-record window; a virtual list's estimates), not frame values; the 76 cold failures that came from
      comparing them pass now. The other 19 failures in that filtered set fail the same on HEAD (issue filed).
- [x] `tools/check.sh <claimed paths>`: PASS.
- [x] `score.py --measure`: 413 cases, 2 REGRESS, both `slice/command filter` bindings 118->132 and 115->129,
      the same numbers issue 828 recorded at 5ab11413 (2026-12-09), so they come from before this task; 5 failed
      commands, as in that issue too. HIT-MEASURE has no regress.
- Out of scope, filed: the 19 gui tests that fail on HEAD in the touched areas; issue 957's
  O(rows entering) on a window shift (it needs keyed or persistent tables, so it goes to the architect).

## r2 (decisions D1-D5 of docs/m10/review-hit-table-incremental-r1-findings.md)

- D1 (C1): `HitIndex::patched` (clip.rs) marks a space dirty only when a changed box's `box_bounds` differ bit
  for bit; shape, cursor, wheel, clip, effect and target changes only write the table entry.
  Test `paint::tests::rounding_one_row_keeps_the_spatial_index` (the Codex repro): red before (spaces_built 1),
  green after. Generator: new edit kind `fields` (shape / wheel / clip, said to the patch) with expected
  spaces_built 0: 3600 steps, 1611 patched, 423 fields-only, 144000 points, all equal; broken variant still
  caught (532 unequal, 141 mismatched points).
- D2 (P1): `tables_differ(frame, a, b)` compares a plain scroller's `max`, `start`, `end` with the cold build;
  a virtual list's (`built_y` set) extents and built range are checked against the list's own live layout
  (`frame`'s scroll state for that key); `recorded` must cover the live `pos`. Broken variants caught: a plain
  scroller's `end`, its `max` (red with the comparison off: "a plain scroller's end" not caught), a recording
  short of its offset, and a virtual list's live `end`, `max`, built range
  (`the_cold_referee_judges_a_virtual_lists_extents_by_its_own_layout`); a cold-only estimate is not a
  difference. The 80 scroll tests that failed cold on comparing scroll entries in r1
  (docs/m10/hit-table-incremental-r2-scrollset.txt) ran cold: 74 pass, 6 fail, all 6 in the HEAD list
  (issue 959), none by the referee.
- D3 (P2): `TablesWork.ends_near` marks each grid root's subtree and ancestors at the walk; the patch bails only
  when a visited node is marked. `HitWork::endpoint_checks` counts the nodes looked at (the visited ones, only
  while some moving node has destination recordings). Test
  `a_resize_beside_a_moving_node_with_endpoints_is_patched` (cold): red with the old all-moving-nodes scan
  (1 walk), green after; a box under the moving node still walks.
- D4: every UI row asserts the UI commit advanced (layout-anim, list wheel/scroll/window ui, zoom anim
  resting); list rows assert the presented offset equals the wheel's (+4) or `offset_of(row)`.
- D5: `showing()` (interact.rs tests) indexes its table with `index_hits()`; the `HitIndex::of` fallback is
  counted as an index build (`clip::tests::a_table_without_its_index_counts_each_index_made_for_it`: 3 views
  of an unindexed table count 3 builds, 0 once indexed). The 20k-row interact test fails identically with
  and without this change (its frame never gets the scroll offset; issue 964).
- HIT-MEASURE (release plain = release cold = debug cold): unchanged from r1 on every row; new key
  `endpoint_checks` 0 on all rows.
- Runs: `paint::` + `clip::` 73 pass plain and cold (plain also ran the 20k interact test: fails, issue 964);
  `score.py --measure`: 413 cases, only issue 828's two `slice/command filter` REGRESS lines, WARNs as in r1;
  `tools/check.sh <claimed paths>`: PASS. Logs: docs/m10/hit-table-incremental-r2-*.log.
- Filed: 962 (placement mutex and 2-frame ring, performance-dx-lead), 963 (scroll offset back to 50, scroll),
  964 (20k interact test, pre-existing), 965 (endpoints judged by count only, architect).
