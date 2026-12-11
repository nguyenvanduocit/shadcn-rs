# APPEND-ALLOC handoff (issues 1001, 1003)

Decision: D382 (performance-dx-lead): an append's allocations that rise with n are a suspected per-row cost (the class
issue 249 closed); a blocking budget breach once attribution shows the growth is in n. Budget: append allocations
spread no wider than 8 across n = 16/1024/4096; recorded and committed counts equal at 100/700/3000 rows.
AGENTS.md invariant: "no per-row work in a long list". Engine lane.

## Evidence so far
- 1001: `engine_cost/append` allocations 81/87/89 → 106/129/157 (score.py WARN, issue 989). Same probe should cover the
  command filter n=10000 bytes rise (1.50e6 → 2.27e6; n=1000 under +20%, so n-dependent, not D283) and the select and
  tab `frame_alloc` rises.
- 1003 (TREE-GREEN-3, c6cd4534): `frame_slot_measure` fails at `crates/gui/src/layout/referee/frame_slot.rs:1702`
  (`sample.alloc <= before_alloc`): insert frame 130/148/176 vs pre-FRAME-SLOT ceilings 97/102/104. Per-site probes:
  all n-growth is in `HitIndex::rebuilt` → `regrouped` → `HitSpace::build`: 25/39/65 allocations at 64/1024/4096
  siblings, because an insert changes the table length and the one space all siblings share is packed again;
  the rest of the publication is 21/21/21, plus a constant +7..+8 elsewhere. `layout::index_step` (cfg(test)) now
  counts the index pack apart and the harness prints `index_alloc`.
- First suspect: 3a476797 HIT-TABLE-INCREMENTAL (D341): `HitIndex::patched` / `rebuilt` repacks a space when the
  table length or a box's bounds change (clip.rs ~1001). ADR-0046 (frame slots) and D359 (the architect closed 960:
  a window shift may cost work in proportion to the ~40-row window, never the list).

## Task
1. Attribute: run `an_append_records_and_commits_a_count_independent_of_the_rows` plain and cold; run the
   `engine_cost` append measure alone reading built/recorded/committed allocations per n; dhat stacks at n=1024 and
   4096. Confirm the hit index repack is the n-growth (and find the +7..+8).
2. Fix at the owner so an insert/append into a big sibling space costs O(entries changed), not O(siblings): e.g. the
   space's packed structure takes inserts/removes incrementally, or an append of k rows packs only the new entries
   (peer prior art: GPUI's BoundsTree inserts incrementally, references/zed/crates/gpui/src/bounds_tree.rs — cite).
   The index must still equal a fresh build (the HIT-INDEX-GEN seeded generator in crates/gui/src/clip/index_gen.rs is
   the referee: extend it with insert/append-heavy edit sequences into one big space, and a broken variant that
   forgets to place an inserted entry must be caught).
3. Red first: a test (or the existing frame_slot_measure assertion and the D382 append budget) failing before the fix.
   After: frame_slot_measure green (no ceiling moved), engine_cost append within the D382 spread, HIT-MEASURE rows
   unchanged or better (tools/measures.txt), and `score.py --measure` shows no REGRESS.
4. If the fix needs a contract change (e.g. ADR-0046's index shape), stop and file it for the architect.

Rules: AGENTS.md. One writer (you). Edit/Write only, no git writes, no /tmp, SHADCN_RS_AGENT=APPEND-ALLOC, filtered
runs (plain and GUI_COLD_CHECK=1), never kill processes you did not start. Paths: crates/gui/src/clip.rs,
crates/gui/src/clip/, crates/gui/src/paint.rs, crates/gui/src/layout/ (claim more with guard.py claim). End with a
`contract-tests:` line (D375). Append results below, run tools/check.sh <paths>, report, stop.

## Results (r1, 2026-12-11)

Research: [docs/research-2026-12-11-append-alloc.md](../research-2026-12-11-append-alloc.md) (GPUI `BoundsTree`,
WebRender `HitTestingScene`; incremental insert rejected under D268/D359).

Attribution (one rebuilt index, one space, 1025 vs 4097 boxes): `Grouped::of` 14 vs 16 (members grown by push),
`HitSpace::build` 21 vs 45, of which `Rtree::pack` 19 vs 43 (stable `sort_by` scratch per STR slice past ~170
entries, four buffers per level, `levels` grown by push). All the n-growth was the space repack's buffers.

Fix (crates/gui/src/clip.rs): every buffer of a repack is sized before it is filled. `Grouped::of` counts then
fills; `Rtree` keeps all levels in one `nodes` buffer with `ends`, writes each level over the leaves' scratch, and
sorts with `sort_unstable_by` (keys end in a distinct index, so the order, and the tree, are the same:
`hit_visits` unchanged); `HitSpace::build` takes its members by value and sizes leaves and loose lists by count.

| measure | before | after |
|---|---|---|
| index rebuild, one space of 100/700/3000/4096 (append, insert, remove) | 24/35/55/64, 23/34/54/63, 23/34/54/57 | 13, 12, 12 at every n |
| engine_cost append n=16/1024/4096 alloc | 106/129/157 | 98/104/106 (spread 8, D382) |
| — recorded_alloc | 43/60/86 | 35/35/35 |
| an_append_records_and_commits (rows 100/700/3000) | (46,16) (57,16) (77,16) red | equal, green plain and cold |
| FRAME-MEASURE insert 64/1024/4096 index_alloc | 25/39/65 | 14/14/14 |
| — frame_alloc (ceiling 97/102/104) | 130/148/176 | 119/123/125, still over: D383 proposed |
| — hit_visits | 74/1099/4377 | 74/1099/4377 |
| slice command filter n=10000 bytes | 2.27165e6 | 2.27165e6 (not the index; issue filed) |
| slice select close n=10 / tab change kept n=5 frame_alloc | 70 / 76 | 69 / 73 |

Generator (crates/gui/src/clip/index_gen.rs): growth sequences into one big space (200 to 3,050 rows: append,
insert, prepend, remove, a box elsewhere), judged against a fresh index, a walk at every box put in and about,
and the tree invariants; a growth at the table's end packs only the space it grew. Broken variant (the last row
put in left out of its tree): 113 unequal, 31 mismatched points, 113 invariant faults over 20 seeds.

Open: D383 (frame_slot_measure ceilings, performance-dx-lead); the command filter bytes rise (issue filed to
performance-dx-lead).

## Results (r2, 2026-12-11)

Review r1: Codex PASS, Claude PASS. D384 settles D383.

- D384 (frame_slot.rs): plain asserts index_alloc equal at 64/1024/4096 and <= 14, frame minus index <= 105/109/111,
  publication (placed, alloc) equal across n; cold asserts frame_alloc <= 1241/12023/45896. Exact, comment names
  D341 and D384. frame_slot_measure green plain and cold. The leftover constant is issue 1008; the command filter
  bytes are issue 1007.
- Codex PLAUSIBLE (clip.rs `Grouped::of`): the `0_u32..` range zipped against the boxes could overflow-panic past
  `u32::MAX` where overflow is checked; now `enumerate()` with a checked conversion (a box with no `u32` place is
  left out, as before). The same pattern in the code r1 wrote (`Rtree::pack`, `SpaceTree::pack`) and the
  pre-existing one in `HitIndex::place` (spaces, named by `u32` in `space_of`) are fixed the same way. No test:
  reaching it needs more than `u32::MAX` boxes.
- Codex NIT: the allocation test's comment says `O(n log n)`.
- Claude NIT: `a_pack_is_the_sort_tile_recursive_tree_node_for_node` (index_gen.rs) pins `Rtree::pack` node for
  node against a reference written apart (the pre-r1 pack: a buffer per level, stable sorts, ties by entry) on a
  shuffled 20x20 grid, 3,001 rows, tied centres, one box and none. Its first draft broke ties by x and failed on
  the grid's rows, which shows it tells packings apart.
