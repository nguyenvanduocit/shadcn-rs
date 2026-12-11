# APPEND-ALLOC r2 verify (kept reviewers): PASS

## Codex: PASS
- u32 range overflow FIXED: Grouped::of (clip.rs:875), Rtree::pack (:1401), SpaceTree::pack (:1232),
  HitIndex::place (:1162) count with usize and convert without panicking.
- O(n log n) comment FIXED (clip.rs:3913).
- D384 assertions match decisions.tsv:385 (frame_slot.rs:1577, :1702). frame_slot_measure plain 17.49 s and cold
  28.32 s, exit 0: index 14/14/14, frame 119/123/125, frame − index 105/109/111, cold 1241/12023/45896,
  publication (2, 21) at every n in both modes.

## Claude: PASS
- STR NIT FIXED: `a_pack_is_the_sort_tile_recursive_tree_node_for_node` compares against an independent stable-sort
  reference; a repro (deleted) of five non-STR variants (NoUpperSort, TieReversed, NoLeafSort, OneXSortNoSlices,
  YFirst) each differs on at least one fixture.
- D384 assertions exact; counts sit on their ceilings; hit_visits 74/1099/4377 unchanged.
- Checked conversions cannot panic; the two `unwrap_or(u32::MAX)` fallbacks cannot fire (bounds shown).
- Runs: STR test + frame_slot_measure 2/2 plain and cold.
- [NIT] HitIndex::place and Rtree::pack clamp (`unwrap_or(u32::MAX)`) where Grouped::of and SpaceTree::pack skip;
  unreachable, consistency only. Not filed.
