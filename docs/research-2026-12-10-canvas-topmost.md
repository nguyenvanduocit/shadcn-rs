# CANVAS-TOPMOST: the canvas hit takes the topmost painted shape

Date 2026-12-10. Task CANVAS-TOPMOST (D334), T5 of `docs/research-2026-12-10-gpui-bounds-tree.md` (h). That note's
peer section covers the search (max-key pruning). This note covers the narrow phase, which it left as "design
tools hit geometry", and records the rule adopted for each part.

## The search: max rank per subtree, best first

Peers: GPUI's `BoundsTree` keeps an internal slot's key as the max of its child (`references/gpui/crates/gpui/src/
bounds_tree.rs:75-77`) and prunes any page whose max key is not above the best (`:592-624`); our UI hit index
does the same with `RNode::top` (`crates/gui/src/clip.rs:990-1008, 1073-1140`). Both are rebuilt or refilled,
never patched for a rank change: GPUI clears its tree each frame (`scene.rs:72-86`), and ours is a static STR pack.

Rule adopted: the canvas tree copy that snapshots share (`Base::tree`) gets a separate `tops` vector, one u32 per
node, the greatest rank under it (`canvas/aabb.rs` `AabbTree::tops`). It is made again in one pass whenever the
copy or the ranks change (`WorldState::restructured`): a fold (the copy is re-cloned) and a rerank (a raise or a
non-top insert, which already rewrite every rank in `O(objects)`). Inserts on top and moves do not touch it: those
objects are `fresh` and searched apart. Keeping the vector out of the tree means a rerank never clones the shared
tree. The search (`AabbTree::descending`) is a best-first walk over a heap keyed by `tops`. It yields leaves
greatest rank first, lazily, and the hit merges it with the fresh objects and the lifted ones (each sorted by
rank) and stops at the first object the shape test and `pick` take.

Failure it avoids: a stale max rank. A node whose `tops` is below a rank under it is opened too late, and an
object lower in the order wins. A node `tops` does not cover counts as `u32::MAX` (opened, never skipped).

## The narrow phase: the painted shape in f64

Peers:
- Fill. WebRender's `path_contains_point` (`references/webrender/gfx/wr/webrender/src/hit_test.rs:519-560`) and
  `test_segment` (`:589-620`): a winding number over the flattened path, flattened within half a device pixel
  (`flattening_tolerance_for_transform`, `:500-517`), then nonzero or even-odd. nsh's `Outline::contains`
  (`references/nsh/crates/nsh-core/src/canvas/hit.rs:320-346`) is the same, with points on an edge inside.
- Stroke. nsh's `stroke_contains` (`hit.rs:349-390`): within half the width of the centreline, joins round,
  past an open end by the cap (butt stops at the end, square extends half the width, round is a disc).
  Ladybird builds the real stroke outline and reaches `thickness / 2 * max(miter_limit, sqrt 2)` past the path
  (`references/ladybird/Libraries/LibWeb/Rust/src/painting/hit_test/mod.rs:70-90`).

Rules adopted (`canvas/mod.rs` `PathBody::takes`, `fill_takes`, `stroke_takes`):
- Fill: WebRender's winding by the rule of the path drawn (`body.path.fill_rule()`), each contour closed as a fill
  closes it, plus nsh's "on the edge counts" widened to "within `slop` of an edge".
- Stroke: nsh's rule in world units, `half + slop`. A butt or square end is a box: the distance from the point to
  the end's rectangle must be within `slop`.
- Text: its box (its shaped lines live in the paint's labels, which a hit's snapshot may not have yet).
- Curves: flattened from the `f64` source within an eighth of the reach, and only near the point. Away from it a
  piece of curve is its chord (`WorldPath::flattened`), which changes neither the winding at the point nor what is
  near it, so a huge path costs its point count, not its curve detail.

Gap and what we chose: none of the peers works in a world of `f64` coordinates at zoom 1e-9..1e9, where WebRender's
device-pixel tolerance has no single scale. The tolerance here follows the reach, with a floor of 1e-9 of the
object's size and at most 24 halvings near the point. Accepted differences from the painted pixels: a miter's tip
past the round join is not taken (at most `half * (miter - 1)`), a dash's gaps are taken (a dashed line is picked
along its length, as design tools pick it), and an object drawn as an LOD box (under 4 px) is hit by its shape,
not its box (under 4 px, within any pointer slop).

## Tests (class -> test)

- 26 (hit the painted shape): `a_hit_takes_the_painted_shape_not_its_box`, `the_shape_test_follows_winding_and_caps`.
- 13 (per-hit work that grows with the stack): `a_hit_in_a_million_stacked_objects_examines_about_log_n`.
- 11 (referee independent of the path it checks): the generator `snapshots_find_what_a_scan_finds_through_edits`
  judges each hit by a scan of every object in z-key order with the shared shape test. It uses no tree, no rank, no
  fresh or live merge. The shape test is checked on its own against hand-worked points.
