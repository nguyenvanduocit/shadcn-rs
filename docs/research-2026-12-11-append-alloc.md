# Research: an append into a big hit space allocates independent of its boxes (APPEND-ALLOC, D382)

Issues 1001, 1003. Engine lane, hit index (ADR-0046 D268 amendment, D341, D359). Brief:
[docs/m10/append-alloc-handoff.md](m10/append-alloc-handoff.md).

## Attribution (measured on HEAD c6cd4534 + tree)

`engine_cost/append` (release, alone): alloc 106/129/157 at n = 16/1024/4096, of which built 46/52/54, recorded
43/60/86, committed 16/16/16. The growth is in the recorded phase. `frame_slot_measure` insert: index_alloc 25/39/65
at 64/1024/4096 siblings, publication 21/21/21.

A per-site probe (a temporary lib test, removed) of one rebuilt index at 1025 and 4097 boxes in one space:

| site | 1025 | 4097 | why it grows |
|---|---|---|---|
| `Grouped::of` | 14 | 16 | each space's `members` grown by `push`: `log2(n)` reallocations |
| `HitSpace::build` | 21 | 45 | below |
| of which `Rtree::pack` | 19 | 43 | `str_sort` used `sort_by` (stable), whose scratch is a heap buffer once a slice passes about 170 entries (4 KB of stack): 16 slices of 256 at 4097, none at 1025; plus four buffers per level (`level`, `next`, `ordered` grown by `filter_map().collect()`, `below`) and `levels` grown by push, and a level more at 4097 |
| `members.to_vec()`, `entries` | 2 | 2 | constant |

So all of the n-growth was the space repack's buffers, as the handoff suspected; the repack itself (`O(n log n)`
work on one space) is the accepted contract (D268, D359).

## Peers

**GPUI `BoundsTree`** (`references/zed/crates/gpui/src/bounds_tree.rs`). The tree is rebuilt each frame by `clear()`
then `insert()` per primitive (`references/zed/crates/gpui/src/scene.rs:52,70`). It does not allocate per frame once
warm: `clear()` keeps `nodes`' capacity (`bounds_tree.rs:115-121`), traversal stacks are reused fields
(`bounds_tree.rs:33-36`, `insert_path`, `search_stack`), and a node's children are a fixed array, "avoiding heap
allocation" (`bounds_tree.rs:73-79`). Its tree is built by incremental insert (`bounds_tree.rs:214-260`), a shape
that depends on insertion order.

**WebRender `HitTestingScene`** (`references/webrender/gfx/wr/webrender/src/hit_test.rs:152-196`). The hit tester is
recreated per frame and shared by `Arc` (as our `HitIndex`); its buffers are sized up front from the previous
scene's counts (`HitTestingSceneStats`, `Vec::with_capacity(stats.items_count)`, `:185-190`), so a rebuild is one
allocation per buffer, not a doubling series.

## Rule adopted

From both: a per-frame rebuilt spatial index costs a fixed number of allocations, whatever its size: every buffer
is sized before it is filled (WebRender's rule: we know each size exactly, so the sizes are computed, not
remembered), and no step takes scratch of its own (GPUI's rule). Concretely:

- `Grouped::of` counts each space's boxes in a first pass, then fills buffers of that size.
- `Rtree` keeps all levels in one `nodes` buffer with their `ends`, sized from the level sizes computed before
  packing; each level is written in place over the scratch buffer the leaves came in; the STR sorts are
  `sort_unstable_by`, which takes no scratch. The sort keys end in the entry's (or node's) distinct index, so the
  order is total and the unstable sort gives exactly the stable sort's order: the packed tree is the same tree,
  node for node (FRAME-MEASURE `hit_visits` 74/1099/4377 unchanged).
- `HitSpace::build` takes its members by value (no copy) and sizes its leaves and loose lists by a count.

Result: 13 allocations for an append into one space of 100, 700, 3000 or 4096 boxes (was 24/35/55/64).

## Rejected

GPUI's incremental insert. Its tree shape depends on insertion order, so an index made from the one before would
no longer equal one made fresh (`HitIndex: PartialEq`, the HIT-INDEX-GEN referee), and per-space R-tree insert and
remove stay rejected under ADR-0046's D268 amendment (D359) until its trigger (more than about 100k hit boxes in
field or RELEASE data). The allocation budget D382 sets does not need it: the repack's work is `O(n log n)` on the
space edited, the same order as the tables pass D268 accepts, and its allocations are now constant.

## Gap left (not this task's contract)

The frame ceilings in `frame_slot_measure` (97/102/104) predate packing the index in the publication (D341). With
the index at 14 allocations the insert frame is 119/123/125: the index's 14 plus a constant +7..+8 that was there
without it (105/109/111). That constant is a budget question for performance-dx-lead (issue filed), not an
n-growth.
