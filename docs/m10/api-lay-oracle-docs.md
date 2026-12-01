# API doc comments for layout/engine (apply in LAY-ORACLE)

API's `missing_docs` pass needs these doc-only edits in the files LAY-ORACLE holds. The line numbers come from API's first diagnostics, so they may have moved since. Match each one to the declaration that was at that line, and put the `///` comment above the declaration's attributes. Don't change any code.

The `cache.rs:295` exception at the end is the only change that isn't a plain doc comment.

## mod.rs

| Line | Doc comment |
|---|---|
| 70 | Identifier type shared by the node's CSS grid names. |
| 71 | Borrowed style exposing the layout properties of this node to Taffy. |
| 82 | Borrow this node's current layout properties. |
| 253 | Per-worker context used to measure this leaf. |
| 318 | Inline margin-box width in logical pixels. |
| 319 | Inline margin-box height in logical pixels. |
| 320 | Baseline below the margin-box top, or `None` to align its bottom edge. |
| 416 | Total child layout queries, including cache hits. |
| 417 | Queries that had to run a layout algorithm. |
| 418 | Calls to leaf content measurement. |
| 422 | Layout jobs dispatched to pool workers. |
| 531 | Cached layout of this node and its descendants remains valid. |
| 595 | Layout properties supplied to the node's algorithm. |
| 596 | Intrinsic content measurer for a leaf, if present. |
| 597 | Children participating in layout, in declared order. |
| 916 | Create a retained node with this style and optional leaf measurer, initially without children. |

## calc.rs

| Line | Doc comment |
|---|---|
| 16 | Coefficient multiplied by the containing-block size. |
| 17 | Absolute offset added after resolving the fractional term, in logical pixels. |

## cache.rs

| Line | Doc comment |
|---|---|
| 171 | Constraints under which the cached result was computed. |
| 172 | Result reusable for the corresponding layout input. |
| 715 | Whether both the layout and size caches are empty. |
| 756 | Discard saved layouts, measurements and pass counts and advance the cache generation. |

**Exception at 295.** Expand `RegionRoot { ratio: bool }` onto separate lines, then document the field `ratio` as: "Whether a CSS aspect ratio above the region permits an extra width derived from height."

## leaf.rs

| Line | Doc comment |
|---|---|
| 32 | Measured content-box dimensions in logical pixels. |
| 33 | Distances from the content-box top to the measured baselines. |

## typed.rs

| Line | Doc comment |
|---|---|
| 71 | Algorithm used to size and place the children. |
| 72 | Whether a linear container places children from the opposite main-axis edge. |
| 77 | Create a horizontal container with forward placement. |
| 85 | Create a vertical container with forward placement. |
| 93 | Create a container whose children occupy the same box. |
| 110 | Align the child's starting edge with the available space's starting edge. |
| 111 | Center the child in the available space. |
| 112 | Align the child's ending edge with the available space's ending edge. |
| 123 | Absolute part of the offset in logical pixels. |
| 124 | Offset proportional to the containing axis length. |
| 128 | Offset with no absolute or proportional displacement. |
| 131 | Offset independent of the containing box size. |
| 136 | Offset proportional to the containing box size, with no absolute displacement. |
| 164 | Placement against the left and right padding edges. |
| 165 | Placement against the top and bottom padding edges. |
| 179 | Horizontal alignment within the stack. |
| 180 | Vertical alignment within the stack. |
| 210 | How the parent allocates space for this child. |
| 213 | Upper bound for the slot's main-axis size, when set. |
| 226 | Use the given slot with no explicit bounds or cross-axis alignment override. |
| 281 | Typed algorithm selected by this container marker. |
| 346 | Start an empty slot list for this container kind. |
| 357 | Number of slots added, including spacers. |
| 362 | Whether the container has received any slots. |
| 382 | Consume the supplied child and return the representation the container stores. |
