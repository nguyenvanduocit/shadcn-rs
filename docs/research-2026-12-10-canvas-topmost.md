# CANVAS-TOPMOST: the canvas hit takes the topmost painted shape

Date 2026-12-10, revised in the r1 fix round. Task CANVAS-TOPMOST (D334), T5 of
`docs/research-2026-12-10-gpui-bounds-tree.md` (h). That note's peer section covers the search (max-key pruning).
This note covers the narrow phase, which it left as "design tools hit geometry", and records the rule adopted for
each part. Review r1 findings: `docs/m10/review-canvas-topmost-r1-findings.md`. The decisions D1 to D4 are in its
fix brief.

## The search: max rank per subtree, best first

Peers: GPUI's `BoundsTree` keeps an internal slot's key as the max of its child (`references/gpui/crates/gpui/src/
bounds_tree.rs:75-77`) and prunes any page whose max key is not above the best (`:592-624`); our UI hit index
does the same with `RNode::top` (`crates/gui/src/clip.rs:990-1008, 1073-1140`). Both are rebuilt or refilled,
never patched for a rank change: GPUI clears its tree each frame (`scene.rs:72-86`), and ours is a static STR pack.

Rule adopted: the canvas tree copy that snapshots share (`Base::tree`) gets separate keys, one u32 per node: 0 when
nothing live is under it, else the greatest rank under it plus one (`canvas/aabb.rs` `AabbTree::tops`, `Tops`).
They are made again in one pass when the copy or the ranks change (`WorldState::restructured`): at a fold, when
the copy is cloned again, and at a rerank (a raise or a non-top insert, which already rewrite every rank in
`O(objects)`). Inserts on top and moves leave the tree alone: those objects are `fresh` and searched apart. Keeping
the keys out of the tree means a rerank never clones the shared tree. The search (`AabbTree::descending`) is a
best-first walk over a heap keyed by them. It never queues a node keyed 0 and yields leaves greatest rank first,
lazily. The hit merges it with the fresh objects and the lifted ones (each sorted by rank) and stops at the first
object that the shape test and `pick` take.

Removals (D1, review Codex 1 and Claude C1). The tree copy keeps the leaves of objects removed or moved since it
was made, so in r1 a hit after a bulk delete opened every dead leaf (8218 examined for 28 before). Mechanism
adopted: when an object leaves its slot, `AabbTree::kill` sets its leaf's key to 0 and walks up the parents,
setting each to the max of its children, until a key is unchanged. That costs one path, `O(log n)`. The keys are
paged: pages of 1024 behind an `Arc`, copied on write, so while a snapshot holds the keys a removal copies at most
one page per node on its path, never the whole vector. Measured at 1M objects with a snapshot held
(`a_hit_in_a_million_stacked_objects_examines_about_log_n`): one removal changes 21 keys and copies 17 pages
(68 KiB, against 8 MB for the whole vector). A bulk delete of 10 000 changes 70 738 keys (7 per removal, because
the paths share their top) and copies each page at most once per held snapshot (1954 pages here), and a hit then
examines 66 nodes. Rejected: counting removals toward the fold. That rebuilds `O(n)` every 512 removals, so a bulk
delete of k costs `k/512 · n`, not `O(k log n)`. Also rejected: a plain `Vec` with `Arc::make_mut`, which clones
all of it on the first removal after a snapshot.

Failure it avoids: a stale max rank. A node keyed below a rank under it is opened too late, and an object lower
in the order wins. A node the keys do not cover counts as `u32::MAX` (opened, never skipped). The generator checks
the keys against a recomputation at every step (`Base::tops_hold`). That check caught a missed rebuild at a
rerank, a missed rebuild at a fold, and a missed kill, each as a deliberately broken variant.

## The narrow phase: the outline the renderer paints

Peers:
- Fill. WebRender's `path_contains_point` (`references/webrender/gfx/wr/webrender/src/hit_test.rs:519-560`) and
  `test_segment` (`:589-620`) count a winding number over the flattened path, flattened within half a device
  pixel (`flattening_tolerance_for_transform`, `:500-517`), then apply nonzero or even-odd. nsh's
  `Outline::contains` (`references/nsh/crates/nsh-core/src/canvas/hit.rs:320-346`) does the same, with points on
  an edge inside.
- Stroke. nsh's `stroke_contains` (`hit.rs:349-390`) re-derives the stroke: within half the width of the
  centreline, joins round, an end by its cap. Ladybird builds the real stroke outline and reaches
  `thickness / 2 * max(miter_limit, sqrt 2)` past the path
  (`references/ladybird/Libraries/LibWeb/Rust/src/painting/hit_test/mod.rs:70-90`).

Where the r1 rule broke (Codex 2, 3, 4). r1 took nsh's road, a second derivation of the stroke, and it disagreed
with the pixels:
- A curve that doubles back was flattened by control-point distance to the chord's line, which is 0 for collinear
  control points, so the turn was lost.
- A square end turned 45° reaches h·√2, past the box the tree held.
- A square end on a path of no length paints a square, not a disc.

Rule adopted (D2): Ladybird's road, one outline for paint and hit. `gpu/path/outline.rs` holds the CPU
transcription of the flatten and joins passes of `gpu/path_compute.wgsl`. It covers Wang's formula, joins, miters,
caps, dots and dashes, and lines cut to a tile rectangle with those to its left moved onto its left edge, so the
winding inside is kept. The GPU is held to it within 1/255 by `paths_are_covered_within_one_level_of_the_exact_area`
and the pixel referee below.

`PathBody::takes` draws the object through it about the point in hit pixels. The reach (half the width plus the
slop) spans 16 px, so the flattening is within 1/128 of the reach. A point is taken when its winding is inside (a
fill's rule, a stroke's nonzero) or when it lies within `slop` of an outline line.

Bounds come from one function, `gpu::path::reach_factor`. It gives the miter limit for miter joins and √2 for
square ends, and both the tree's box (`Placed::ink`) and the renderer's own bound use it.

Scale and huge coordinates (D4). The scale follows the reach, never the path's length, with a floor of 2^-32 of
the point's coordinates, so a cut about the point is a real box in `f64`. When the object reaches more than 2^18 hit
pixels from the point, it is first cut about it in `f64` (`WorldPath::near_scaled`), as the renderer's `cut_about`
cuts a huge object. The path, the stroke width and the dashes are scaled in `f64` before any `f32` holds them, so a
scale past `f32`'s range (7e-150 at 1e160) still works.

`clip_segment` was a Liang-Barsky parameter along the whole segment. On a line from -1e200 to 1e200 a cut 16 wide
rounds to t = 0.5 at both ends, so the renderer painted nothing there and the hit took the fill under it. It now
cuts one side at a time and puts the crossing exactly on that side, as `clip_polygon` already did.

Renderer defect found by the referee, and fixed in both copies. `connect` swept a minus-side round join's arc from
`a`, but on that side `from` lies at `b`. The arc ran backwards (from, near `to`, …, near `from`, `to`). Under
nonzero that usually still covered, with winding -1, but at a cusp it cancelled the other side's +1 and left a
hole past the tip, at some scales only. The GPU, with the fix reverted, showed holes at zooms 0.75 to 0.875. Also, on a turn right back (`back`), only
the plus side is outer now, whatever sign the rounded cross has.

Text stays its box, because its shaped lines live in the paint's labels. Remaining known differences:
- A hairline (width under one hit pixel) is judged at hit scale, not view scale. That only matters when the slop
  is over 31 half-widths, and then the slop dominates.
- A dashed stroke cut about the point starts its dash phase at the cut. The renderer's `cut_about` does the same.
  Filed as an issue.
- An object drawn as an LOD box (under 4 px) is hit by its shape.

## Referee by pixels (D3)

`hits_agree_with_the_pixels_the_gpu_paints`:
- Setup: 200 seeds, each a world of 12 objects in one opaque colour each. The objects are rects, quad fills, polylines with
  random cap, join and miter limit, curves that double back, dots of no length, cubics, dashed lines and turned
  square ends.
- Method: the GPU paints the world. At a sample whose neighbourhood (1 + ceil(slop) pixels) is one uniform colour,
  the hit must be that colour's object, or none on white. It shares nothing with the hit but the world.
- Run: over 40 000 samples are judged.
- Caught on r1 code, by kind:
  - Codex 2: the doubling curve, seed 0.
  - Codex 3: the turned square end, which needed widths to 30.
  - Codex 4: the dot.
  - Dash gaps taken.
- Caught after the outline change:
  - The `f32` scale floor (seed 2).
  - The renderer's cusp hole (seed 5).

## Tests (class -> test)

- 26 (hit the painted shape):
  - `a_hit_takes_the_painted_shape_not_its_box`, `the_shape_test_follows_winding_and_caps`
  - `a_curve_that_doubles_back_is_hit_where_it_is_painted`, `a_diagonal_square_end_is_hit_at_its_painted_corner`,
    `a_zero_length_square_end_is_hit_as_a_square`
  - `a_curve_turning_right_back_is_painted_and_hit_past_its_tip` (GPU at 48 zooms)
  - the pixel referee.
- 5 (odd numbers): `strokes_at_huge_coordinates_are_hit`, `a_hit_survives_a_pick_that_edits_the_world_and_odd_numbers`.
- 13 (per-hit work that grows with the stack): `a_hit_in_a_million_stacked_objects_examines_about_log_n` (raise,
  fold, one removal, bulk delete) and `a_hit_after_removals_examines_about_log_n`.
- 11 (referee independent of the path it checks):
  - The generator `snapshots_find_what_a_scan_finds_through_edits` judges each hit by a scan of every object in
    z-key order. It uses no tree, no rank and no fresh or live merge, and checks the keys at each step.
  - The pixel referee judges the shape test against the GPU.
