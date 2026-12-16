# IMA-EXTENT r1, Claude reviewer (af254585a0dc45b36)

**Verdict: FAIL**

## IMPORTANT

### I-1. A child's question is inner − margins and nothing saturates it

This is systemic and falls under class 63. Legal styles reach 1.8e38, infinity and NaN in release; debug panics
with class 63 instead.

**Root cause.** D460 and ADR-0055 §7 claim that if every entry and every container's own size is bounded, then
everything below them is bounded. That claim misses the value handed down to a child: `inner − margins`. With
negative margins that value is several times E. Two places then pass it on unbounded:

- block's known-width branch passes it through as is;
- a sub-100% percentage margin resolved against that oversized parent size triples it at every level.

**Code path:**

1. `block.rs:1105-1107` resolves the margins against `container_inner_width`.
2. `block.rs:1218`, `:1252` and `:1125` compute `stretch_width = (inner - margin_sum).max(0)`, with no `bound`.
3. `block.rs:1321` and `:1338` put that value into `known_dimensions.width` and `available_space`.
4. `reads.rs:427 child_layout` checks the question only in debug (`domain.rs:427`). `enter_question` runs only on
   Taffy's `compute_child_layout`.
5. The child at `block.rs:498` takes `known_dimensions.width.unwrap_or_else(|| bound(...))`, so the known value
   bypasses `bound`.
6. `run_own` marks the node `sized = true`, so in release `domain::sized` checks only its lines.
7. Flex has the same shape at `flex.rs:2608`: `available_space: size_sub(container_size, margin.sum_axes())`.

**Repro, release.** The repro uses `BoxStyle` with `.settled()` and walks every box and every traced question.

| Case | beyond | nonfinite | largest |
|---|---|---|---|
| Block, margins −100%, 100 levels at width 100 | 585 | 208 | 1.82e38 |
| Block, margins −E px, 4 levels | 22 | 0 | 2.68e8 |
| Flex column, margins −100%, 100 levels | 780 | 266 | 1.82e38 |

The flex questions carry NaN values, and questions are cache keys. That is #1147's mechanism again.

**Repro, debug.** It panics with `class 63: a question outside the layout domain ... known_dimensions.width =
53144100`.

**Why the referee missed it.** The typed generator draws margins only from {0, 2, 5} (`typed_layout.rs:2690`), and
`extent_cases` has no negative margins and no percentage margins.

### I-2. Own-grid `Track::Px` lengths skip style entry and every release guard

This is minor and falls under class 63.

**Code path:**

- `BoxStyle::lengths_inside` and `bound_lengths` leave out `grid_template_*` and `grid_auto_rows`.
- The engine's own grid has only the `placed()` location repair (`grid.rs:1603`).

**Repro.** Columns `[Px(1e30), Px(10)]` with block children.

| Build | Result |
|---|---|
| Release | beyond 7, largest 1e30 |
| Debug | class 63 fault |

## NIT

- **N-1. The ratio guard's broken variant.** It was not observable on the reviewer's own construction either, so
  the engineer's claim holds there. The guard is still untested; no gap was shown.
- **N-2. ×0.9975 is a codegen artefact.**
  - The guards-as-identity build is 77 KB larger than the guards-on build.
  - Reviewer's runs: current 7,292M instructions, after15 7,297M, off15 7,310M. Pre-IMA-KEYS was 7,273M, so the
    current tree is ×1.0026.
  - The budget holds, but "guards add no instructions" is not established. The report should state ±0.3% noise.
- **N-3. Writes after `settled()`** at `patch.rs:1247-1252` (icon) and `layers.rs:328-330`. These are likely
  contained by the leaf's run-exit; there is no repro.
- **N-4.** `NodeStyle` implemented outside the crate and the `taffy::Style` fixtures skip style entry. Document
  them as outside the guarantee.

## Accepted

- `taffy_fixtures` are bit-identical.
- `depth::` extent tests pass, 5 of 5.
- The referee is independent (class 11). Its gap is coverage, not independence.
- #1149 disposition: #1163, #1164 and #1165 are justified.
- #1166 and #1146 predate this change. For in-domain values every guard is the identity, so the diff cannot cause
  a release-only difference.

## Suggested direction

- Saturate the derived child sizes: block's `stretch_width` and `available_width`, flex's `size_sub` and its
  cross-axis stretch.
- Bound block's known-width branch.
- Clamp `Track::Px` at style entry.
- Add negative margins, percentage margins and large tracks to the generator.
- Extend the class 63 text to cover values handed to a child that are derived by subtracting negative margins.

Failure classes probed: 63, 11, 50, 34, 9.
