# Research: a size answer that carries margins (L2-COUNTS-B, issue 95)

Contract: what a node's cache keeps for a size question (ADR-0014's cache, ADR-0039's batch: "the parent then asks
each in turn and finds its answer cached"). ADR-0014 cites Taffy's cache for keys, not for what an entry holds.

## Peers

- **Taffy 0.15.1** keeps a size question's answer as a `Size<f32>` (`references/taffy/src/tree/cache.rs:210`) and
  rebuilds a hit with `LayoutOutput::from_outer_size` (`:291`), which zeroes `top_margin`, `bottom_margin` and
  `margins_can_collapse_through`. So it does not store an answer that carries any of them
  (`references/taffy/src/tree/cache.rs:320-330`). Its final-layout entry keeps the whole `LayoutOutput` (`:208`,
  `:317-320`).
  Failure it avoids: a hit that loses a block's margins. Failure it keeps: such an answer runs again at every ask.
- **Servo** keeps the collapsed margins with the cached result: `IndependentFormattingContextLayoutResult::
  collapsible_margins_in_children` (`references/servo/components/layout/layout_box_base.rs:402-411`). A block in its
  parent's formatting context is reused only under the same `collapsible_with_parent_start_margin` and
  containing block (`layout_box_base.rs:291-331`), and is not cached under floats (`sequential_layout_state`,
  `references/servo/components/layout/flow/same_formatting_context_block.rs:96`).

## Rule adopted

Servo's: a size answer is kept whole, size and margins (`cache::SizeAnswer`), as a final layout's answer already
is. What the margins depend on is already in the entry's match: the sizing mode and which vertical margins collapse
(`cache::mode_of`, Servo's `collapsible_with_parent_start_margin`), the parent's width where the node's own
percentages (margins included) read it (`Reads::parent`), and no floats (`compute_against` does not cache a box in
a formatting context with floats, Servo's `sequential_layout_state`). `verify` judges a size answer whole.

Failure avoided: issue 95. A batched block's size answer was dropped, so the parent's turn ran the block again
(3.67 misses a node in parallel against 3.00 in sequence), and a typed parent that asks a block the same size
question twice ran it twice on every schedule (the generator's seed 25 once it had blocks).

Rejected: not batching a question whose answer the cache would drop. It needs a predictor that restates the block
algorithm's early returns (failure class 26), it leaves the sequential reruns, and the batch loses parallel work.

Cost: an entry grows by 20 bytes; `layout_bench 5000` one-thread cold instructions x1.0045 (see the handoff).
