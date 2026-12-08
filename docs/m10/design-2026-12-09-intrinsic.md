# GUI-INTRINSIC design (issues 311, 397, 711, 712, 716; engine lane)

Owner: architect. Decision row: see `docs/decisions.tsv` (GUI-INTRINSIC). Perf-DX: neither rule adds work on a
hot path. Rule B removes intrinsic probes below a marked node, and rule A adds one `ceil` to an existing
measure.

Two contracts. Each rule sits in the one place in the engine that every query of its kind already goes through.
Neither rule needs a new `Lay` slot. A `Lay` parent and a CSS parent reach a child through the same
`Node::asked` and leaf `measure`, so one rule serves both.

## A. A text leaf's intrinsic width can round up to a whole logical px (712/716)

**Value.** Blink sizes a menu-list `<select>` as `LayoutUnit(ceilf(max option width)) + paddings`.
The ceil applies to the widest shaped option, before padding is added
(`references/chromium/third_party/blink/renderer/core/layout/layout_box.cc:358-386`). Our native select stacks
its option labels in one grid cell, so the field's content width is `max(label widths)`. Since
`max(ceil(w_i)) = ceil(max(w_i))`, ceiling each label reproduces Blink exactly. No container-level rule or second
probe is needed.

**Rule.** A `Text` leaf marked `width_rounds_up` returns `ceil(w)` for its own shaped width `w` whenever the
layout did not give it a width (`known.width == None`). This covers MinContent, MaxContent and a definite
available width when the text answers with its own width. One exception: a wrapped line that answers `given`
(the "takes all the width it was given" branch) keeps `given`. The rounding is in logical px, which are CSS px.
The leaf keeps its exact line metrics, glyph positions, paint and hit testing, and its height. A known or
stretched width keeps its value.

**API.** `Text::width_rounds_up(self) -> Self`. The flag is **not inherited** and belongs to that leaf only,
as in Blink, where only the select's own option text is ceiled. NativeSelect sets it on its option label rows
(`crates/shadcn/src/native_select.rs`, the `text_bound(...)` in `labels`). Inherited font, tracking, case and
direction still come through the one shaping path.

**Files.** `crates/gui/src/layout/leaf.rs`: the flag lives on `Leaf::Text` and is part of the leaf's equality.
Toggling it then invalidates the leaf's measure cache and its ancestors' intrinsic answers, as a text edit does.
Apply it in **both** `measure_pair` (the fast min/max path, `leaf.rs:279-317`) and `measure_inline`
(`leaf.rs:319-361`). Also change the `Text` builder and the API snapshot `docs/api/gui.txt`.

**Failure cases.** (1) Only one of the two measure paths rounds. Since `engine/mod.rs:2235-2257` picks
`measure_pair` for leaves alone, the answer would then depend on which path ran. (2) A toggle does not
invalidate, so the warm and cold answers differ. (3) The rounding leaks into a known or stretched width, or
into wrapped text answering `given`. (4) A centred or right-aligned rounded leaf moves by less than 0.5 px.
That is a NIT under the sub-visible rule and is accepted.

**Referee.** A unit oracle in the leaf tests checks, for seeded strings, fonts and tracking, that
`flagged(min|max) == ceil(unflagged(min|max))` through both paths. Broken variants: drop the ceil from
`measure_pair`, and drop it from `measure_inline`. Each must fail. The NativeSelect Invalid scenario
checks unringed widths of 94 px in Mira, 114 px in Vega and 104 px in Lyra, plain and
`GUI_COLD_CHECK=1`. The pinned Chrome verdict measures painted widths of 98, 120 and 106 px,
including 2, 3 and 1 px of ring on each side respectively. See the r1 handoff and issue #713.

## B. A box whose width ignores its content (311 → 397/711)

**Value.** shadcn's CardHeader is `@container/card-header`, which is `container-type: inline-size`. Under
css-contain-2 §inline-size containment, the box's intrinsic inline sizes are computed as if it had no content.
Its padding, border and own width still count. It still lays its children out at the width it ends up with,
and its height still comes from them. So the header never widens a fit-content card, and the title and
description wrap to the width the content gives the card. Chrome gives 352 px (unringed) for InputOTPForm,
where we give 448 px, and 325.2 px for MessageScrollerAnimation (Mira), where we give 384 px.

**Rule.** For a node marked `width_ignores_content`, when `Node::asked` (`engine/mod.rs:1017`) receives a
query with `known_dimensions.width == None`, it sets the known width before the cache lookup and before the
node's algorithm runs. The width it sets is:
- `SizingMode::ContentSize`: the width transferred by `aspect_ratio` from a known height, or `pb`,
  the horizontal padding plus border. The parent applies the node's own size, min and max.
- `SizingMode::InherentSize`: its resolved preferred width, a width transferred from a definite height,
  or `pb`. Apply transferred min/max height constraints and then explicit min/max width constraints.
  Respect `box-sizing` and floor the width at `pb`.
- Leave known widths and `display: none` queries alone.

This holds because our engine follows Taffy's convention that an unknown width is always a content-based
question. Stretch and `fill` arrive as a known width: block children get a stretched known width, flex and
grid stretch pass it, and `Lay::fill` passes it. With content treated as empty, min-content = max-content =
fit-content, at `pb` before preferred sizing or an aspect-ratio transfer. Every intrinsic query (flex base
size, automatic min size, grid track contributions, `hug`/`fit` slots, abspos shrink-to-fit) therefore gets
the as-if-empty answer, and the final layout still runs the node's own algorithm at its real width.
Content-based queries at the same height and style also fold into one cache key, so
nothing below the node is probed for an intrinsic width. That is the performance purpose of CSS containment,
kept.

**API.** `Div::width_ignores_content(self) -> Self`, a `BoxStyle` field (`crates/gui/src/layout/boxstyle.rs`)
read through a new `NodeStyle::width_ignores_content()`. A BoxStyle diff already invalidates layout. This
ports the value, not `contain`/`container-type`: there are no container queries, no block-axis or full size
containment, no `contain-intrinsic-size`, and no layout containment. Baselines are unchanged, which matches
inline-size containment. Our inline axis is width, since there are no vertical writing modes. Revisit if
they arrive. CardHeader (`crates/shadcn/src/card.rs:47`) calls it in every style whose React source has
`@container/card-header`.

**Files.** `layout/boxstyle.rs`, `layout/engine/mod.rs` (`Node::asked`, and composing with `asked_typed`: the
injection runs first, so typed `limits` sees a known width), `element.rs`/builder, `docs/api/gui.txt`, and
`crates/shadcn/src/card.rs`.

**Failure cases.** (1) A path asks a child's intrinsic width without `Node::asked`. The leaf pair fast path
(`engine/mod.rs:2235`) must skip a marked node, and so must any `row`/`stack` shortcut that reads a child's
cached answer directly. (2) A block or `fill` child arrives with an unknown width and collapses to `pb`. The
cure is a known width from the parent, never an exception in the rule. (3) A toggle leaves a stale ancestor
intrinsic cache. (4) `asked_typed` clamps after the injection and changes it. (5) The answer depends on
whether the node has children. An empty marked node and a full one must give the same intrinsic answer.
(6) Descendants grow the width transferred from a definite height, or a zero content contribution
hides a min/max height transfer. The transfer and its constraints still contribute to the answer.

**Referee (independent of the live path).** The **emptied twin**: for a tree with marked nodes, build a
second tree in which each marked node keeps its style and has no children. Every ancestor's min-content and
max-content width (the root laid out at MinContent and MaxContent available) must equal the twin's. The twin
uses no containment code at all. A broken variant, where `asked` ignores the flag, must fail. Excluded:
ancestors whose intrinsic width reads descendant heights, such as a wrapping column. The ratio referee
puts generated content in an atomic inline so its incoming width query has no assigned height. It checks
a definite height, equal min/max heights and an auto height. **Generator edit:**
the seeded layout generator (`crates/gui/src/layout/tests.rs`, `Spec` and `mutate`) toggles the mark
and generates all three ratio cases. Every step is judged against a cold rebuild, and the twin oracle runs
on the generated trees. **Scenarios:** InputOTPForm and
MessageScrollerAnimation cards match the Chrome widths above in Mira and Nova, plain and cold.

## Peers

- **Blink** (the reference): size containment short-circuits intrinsic sizing to border, scrollbar and
  padding plus the override (`references/chromium/third_party/blink/renderer/core/layout/length_utils.cc:1913-1943`,
  "Size contained elements don't consider children"). The override is `contain-intrinsic-inline-size` or 0
  (`layout_box.cc:1175-1180`, `layout_input_node.cc:241-258`). The predicate is `ShouldApplyInlineSizeContainment`
  (`layout_object.h:686-689`). Blink answers before the children are asked, as our `asked` injection does.
- **Ladybird**: `size_contained_content_inline_size` answers `explicit_intrinsic_inner_inline_size` (0 without
  `contain-intrinsic-*`) ahead of content, and skips orthogonal flows
  (`references/ladybird/Libraries/LibWeb/Rust/src/layout/sizing_context.rs:3209-3228`). `container-type:
  inline-size` implies it, except on table boxes (`references/ladybird/Libraries/LibWeb/Rust/src/layout/node_facts.rs:48-56`).
  Its regression tests cover inline-block and flex items with `contain: inline-size` and `container-type`
  (`references/ladybird/Tests/LibWeb/Layout/input/css/inline-size-containment-intrinsic-inline-size.html`,
  WPT `contain-inline-size-grid-stretches-auto-rows.html`). These are cases our scenario set copies: inline
  shrink-to-fit, a flex item with a basis, and grid auto rows.
- **Gap in Rust peers**: Taffy 0.15.1 documents size and inline-size containment as "not currently implemented"
  (`~/.cargo/registry/.../taffy-0.15.1/src/style/mod.rs:533-536`). Servo leaves "TODO: We need to handle CSS
  Contain here" in its sizing (`references/servo/components/layout/style_ext.rs:765,895,985`). So there is no
  Rust prior art. We adopt Blink's rule, answered at the query boundary.

## Alternatives rejected

- A: a container-level "intrinsic content width rounds up" rule. It needs a probe and then a second pass, or a
  post-hoc resize of an already placed box. A: a NativeSelect-measured fixed width. It cannot see inherited
  typography or class overrides (716).
- B: a `Lay` slot option. It misses CardHeader, whose parent is a CSS flex column (`card.rs:30`). B: a zero
  min/max-width hack on the header. It changes the final width as well, not just the contribution. B: CSS
  `contain` as a general style. That is mechanics we do not need.

## Revisit when

A vertical writing mode lands, since inline would no longer be width. Or a component needs
`contain-intrinsic-size`, in which case `pb` gains a declared content width. Or a field case shows ceil
rounding needed beyond the select. If so, widen A to a container rule with a measured cost.
