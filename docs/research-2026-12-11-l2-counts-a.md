# Research: an answer at a known height from an answer at the same width (L2-COUNTS-A, issues 91, 92, D372)

ADR-0027 and ADR-0039 cover the cache and its keys but no peer rule for reusing an answer across a change of
the block size (height). Two peers, read for that rule and its failure cases.

## Taffy 0.15.1 (the algorithms we port)

- `src/tree/cache.rs:254-280` (`Cache::get`): a size probe hits only on an equal key (known dimensions and
  available space, definiteness, the parent's inline size, the axis). No answer stands for another height.
  Taffy keeps the answer of a width-alone probe and a both-sizes probe apart (`size_is_valid_for`): a
  one-axis answer may hold garbage in the other axis. We keep that: only the width of an answer is reused.
- `src/compute/leaf.rs:41-64, 101, 151-154`: a leaf's known size is clamped by its min and max (the ratio
  carries a min across axes) and floored by its padding and border. So "the answer at a known height has
  that height" is false for a leaf with a min or max height, vertical padding or border, or a min width a
  ratio carries into a min height. Our rule names those and leaves them out (`Node::heights_read`, `known`).
- Content-size probes (`SizingMode::ContentSize`) do not read the style's size: `compute/leaf.rs:41-47`
  (our `engine/leaf.rs` 95-105) applies the ratio whenever exactly one axis is known. A ratio leaf whose
  style sets its width as a length still turns a known height into a width there. Issue 91's tightening is
  therefore per sizing mode: `width_reads_height` (inherent size) and `content_width_reads_height`.

## Blink LayoutNG (the closest rule: a cached result across a block-size change)

- `third_party/blink/renderer/core/layout/layout_utils.cc:176-184`: the size-based cache status. A result is
  reused when the inline size is the same (`:195-196`), and the new block size is computed by the layout's own
  size function (`ComputeBlockSizeForFragment`, `:290-292`), with the border and padding and the min and max.
  A changed block size "without affecting any descendants" is a simplified layout, not a full one.
- Its failure cases, named in the code: flex, grid and fieldset containers whose children size themselves
  from the parent's final block size (`:239-269`, a stretched or flexed child under a fixed block size), and
  descendants that depend on a percentage block size (`:271-288`, `:330-346`). In both the inline size or
  the children's layout reads the block size.

## Rule adopted

On a miss of a both-sizes size question at a known height above zero, the cache answers from an answer
at the same width limit (alone or both sizes, any height) when the node's width reads no height in the
question's sizing mode and the node's answer at a known height is that height. Blink's two conditions map
to ours: "the inline size is the same" is `width_reads_height` false (D094/D095's flag, now per mode), and
"the block size is computed, not guessed" is `known_height`, true only where the algorithm's own answer
is the known height: a typed container (its key's known height is already `typed::limits`' clamped and
floored `Exact`, and `typed::outer` returns it), and a leaf with no own min/max height, no vertical
padding or border and no ratio-carried min width. CSS containers (Blink's flex/grid failure cases) are
left out. A zero height is left out: an empty leaf's margins collapse through it there, which a size alone
cannot carry. The answer is stored as a run's would be, so a later check (`take_check`) re-asks it.

## Gap

Neither peer answers a *different* height from a cached answer without a layout: Blink's hit needs the same
block size, and its simplified layout still runs the node. Ours skips the run where the height is all that
changes and provably nothing reads it. The risk this carries (a width that does read the height) is the
one D372 names; the seeded question generator (`engine/cache_precision_tests.rs`) judges every answer
against a fresh node with the path off, and catches the variant that takes the path on a flag-set node.
