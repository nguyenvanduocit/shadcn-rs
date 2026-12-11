# Research: an incremental hit table (HIT-TABLE-INCREMENTAL, D341)

Spec: [docs/research-2026-12-10-gpui-bounds-tree.md](research-2026-12-10-gpui-bounds-tree.md) (g) "Incremental hit
table" and (h) T3. Issues 918, 956, 957, 958. Engine lane.

## What we measured first (HIT-MEASURE, before)

```
zoom anim resting:  10 walks / 10 frames, 0 builds
list wheel ui:      10 walks, 10 builds
list scroll ui:     10 walks, 10 builds
layout-anim resting/moving: 10 walks, 10 builds
```

Diagnosed with a temporary dump of what the walk changed (removed):

- `zoom anim resting` (956): the walk's only change is the moving node's `MovingNode::moving.transform.scale`, the
  UI's sample of the running scale. One entry. The walk is triggered by `node.moving.is_some()` (paint.rs, rewrite).
- `list wheel ui` / `list scroll ui` (957): the window stays 0..38 in both cases. The only hit that changes is
  entry 154, the list's scrollbar thumb, a laid-out node whose `rect.y` moves by about 3e-5 px per scroll of a
  million rows. The walk is triggered by the scroll container being visited (`node.scroll(SIGHT).is_some()`) and
  by the thumb's `hit_changed`. One hit, in a space (transform 0) of a few boxes, and one scroller entry.
- `layout-anim`: every box moves. That is O(changed) = O(N) by construction.

So in every measured case the walk rewrites at most a few entries, and the index build re-packs every space for
one changed box.

## Peers

**Chromium (Blink paint chunks to cc layers).** Hit-test data is carried per paint chunk
(`third_party/blink/renderer/platform/graphics/paint/hit_test_data.h:16-40`: touch-action rects, wheel rects, the
scroll hit-test rect, compared by value). A repaint that does not change a chunk's structure takes the
repaint-only path: `NeedsFullUpdateAfterPaintingChunk`
(`third_party/blink/renderer/platform/graphics/compositing/paint_artifact_compositor.cc:531-600`) returns false
unless the chunk's identity, properties, bounds or foreign layer changed. A full compositing update follows only
from those. Then each pending layer rebuilds its touch-action and wheel regions only when its own chunks changed
(`pending_layer.cc:840`, `UpdateLayerProperties(layer_selection, chunks_unchanged)`, which reaches
`paint_chunks_to_cc_layer.cc:1745-1776` `SetTouchActionRegion`). Regions are in layer space, so a layer offset
change does not rebuild them (`pending_layer.cc:615-618`, a comment that names this as the optimisation, and the
DCHECK that guards it). The viz-side list (`cc/trees/hit_test_data_builder.cc:128-166`) walks every layer each
frame, but its entries are per surface layer, a handful.

- Rule adopted: a structure-preserving change patches the entries it touched; a structural change (an entry
  added, removed, or its routing changed) takes the full path. Regions are rebuilt per container (layer, for
  us a transform space), only where that container's entries changed. A transform-only change rebuilds no region.
- Failure it shows: crbug 1237389 / 1230104 (cited at `paint_artifact_compositor.cc:552-559`), a missing
  `SetNeedsUpdate` let a repaint-only update keep stale properties. Their answer was a check that compares the
  properties before trusting the cheap path. Ours is the cold referee below: every patched frame's tables are
  compared with a cold full walk.

**WebRender.** One `HitTester` per document, shared with the API thread through `SharedHitTester`
(`webrender/gfx/wr/webrender/src/hit_test.rs:18-41`: an `Arc<HitTester>` swapped under a mutex, `get_ref` clones
the Arc), so every thread that hits uses the one built. It is rebuilt whole (`render_backend.rs:761-768`
`rebuild_hit_tester`) whenever the scene, a scroll offset (`render_backend.rs:583-589`) or a dynamic property
(`render_backend.rs:2155-2158`) changes, and lazily at the next hit (`render_backend.rs:567-569`).

- Rule adopted: one index per table, made once and shared by reference with every thread that hits it (issue
  958). Our version attaches it to the table it indexes, so it travels with the table through the commit, the
  compositor's scene and the presented frame, and a hand-made frame whose table has no index is still correct.
- Failure it shows: the whole rebuild on every scroll and property change is exactly the per-frame cost we
  measured. We keep the boxes in their transform space (ADR-0016 property trees), so scroll and motion change
  only placements (`HitIndex::spaces_at`), never the boxes' trees.

**GPUI.** Hitboxes are cleared and rebuilt each frame (`gpui/crates/gpui/src/window.rs:1151`) and hit by a
linear reverse scan (`window.rs:1185-1206`). Cached views copy their previous range of hitboxes
(`reuse_prepaint`, `window.rs:4799-4805`). The copy is O(reused); nothing is indexed.

- Rule adopted: copy-on-write of the unchanged part is acceptable (our `Arc<[Hit]>` tables are shared with the
  render thread, so a changed table is a new allocation, a memcpy of N entries; no per-entry work).

## The gap

No peer patches a spatial index of the hit table per changed entry while keeping it identical to a fresh build,
and none shares one index with the table across threads while staying correct for a table that comes without
one. Chromium rebuilds per layer and keeps no spatial index (cc regions are `cc::Region`s, walked per hit).
WebRender rebuilds whole. GPUI scans.

Our gap to fill:

1. The paint side: a record that visits a few nodes must change only their entries (scrollers, hits,
   recipients, moving nodes, texts, drawings), with no walk of the frame, and fall back to the walk for any
   change that would move another node's entry (cursor, wheel routing, component instance, a scroll container's
   routing, the modal floor, an entry added or removed, a moving node with endpoint recordings). The rule that
   decides each entry stays one function, shared by the walk and the patch (class 26).
2. The index side: rebuild only the spaces whose boxes changed (members or bounds), reuse the others by
   reference, and keep the space tree packed last so placement refits rather than re-packs. The result must equal
   `HitIndex::build` of the same table, structurally (class 11 referee: a fresh build, and a walk of the table
   with `takes`).
3. Sharing: the index is made by the table's producer (the painter), as `TableIndex` already is, and carried with
   the table. A thread never builds one for a table that came with one.

What stays O(N): the copy of a changed `Arc<[Hit]>` (memcpy), and a structural edit's walk. The latter rides on
paint's order-edit walk (`record_ordered`), which already visits every published node; making that O(entering)
is a paint-structure change, not a table change, and is filed, not done here. A space whose boxes changed is
re-packed whole (STR); a dynamic R-tree insert was rejected in (g) and nothing measured here reverses that.

## Failure cases to test (from the peers and our classes)

- A patch that misses an entry (Chromium's missing SetNeedsUpdate): referee = cold full walk compared by value
  (`scene_differs` extended to the hit, scroll, moving and text tables), plus a broken variant.
- An index patched from a stale space: referee = fresh `HitIndex::build` and a `takes` walk; broken variant skips
  the rebuild of one moved space.
- Two threads hitting one table (958; class 29, class 16): one build in total, the placement of one thread's
  frame never served for another's.
- A hit after a partial patch lands where the box is painted (class 26).
