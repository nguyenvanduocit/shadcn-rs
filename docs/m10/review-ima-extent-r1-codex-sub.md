# IMA-EXTENT r1, Codex slot (fresh Claude per D456, a5a1de58b47a16150)

**Verdict: FAIL.** There are two IMPORTANT findings, both in class 63.

## F1. Values computed from in-range operands are not guarded (systemic)

D460 treats a container's own size as the only own sum that compounds. It treats placement margins and a child's
question as copies of values that are already in range.

Four producers break that assumption:

| Producer | Code |
|---|---|
| Auto margins (free space divided by count) | `row.rs:1196`, `row.rs:1225-1228`, `flex.rs:2169`, `flex.rs:2222-2238`, `block.rs:1386-1396` |
| Available space minus negative margins | `block.rs:961`, `row.rs:688` |
| `line_cross` plus margins, used to stretch siblings | `row.rs:1145-1175` |
| Typed overlay `Edge::Span` (`len - a - b - m`) | `typed.rs:2007` |

In release, own placements check only their location (`domain.rs:216`). The placement fields and the questions are
checked only in debug (`domain.rs:265`, `domain.rs:411` via `reads.rs:427`).

**Repro.** Public `Node<BoxStyle>` with settled styles and every value at most 2^25. Release output:

```
block_auto_margin     mar.r = 67108864; question available_space.width 67108864; saturated 0
row_cross_auto_margin mar.t = 67108864; question available_space.height 67108864
row_main_auto_margin  mar.r = 67108864
row_stretch_line_cross question known_dimensions.height 67108864
typed_overlay_span    question known_dimensions.width 100663300
```

In debug every case panics with the class 63 assertion. Release and debug therefore diverge, and ordinary CSS
crashes a debug build.

## F2. Typed `Lay` lengths never pass an entry guard

Four typed inputs skip any entry clamp:

- `Slot::Fixed(px)`;
- `Item::min` and `Item::max`;
- `Offset::px`;
- `Offset::fraction`, a percentage multiply at `typed.rs:153`.

`typed.rs:1352` produces `Limit::Exact(clamp_main(px))` and does not check it.

**Repro.** `r.fixed(6e25, child)`. In release the child is asked a width of 6e25. In debug it panics.

## NITs

- R6 (`each_extent_guard_is_needed`) proves each guard is needed, not that the list of guards is complete. No
  generator draws magnitudes near ±E, auto or negative margins, overlay spans or `Lay` values. (Class 28.)
- The ratio broken variant escaped nothing on the reviewer's own construction either, so it is a test gap, not a
  hole.
- Calling `extent_style` BETTER overstates it: the difference is one f32 step at 2^25. That is acceptable under the
  tiny-numeric rule.
- `extent_fr_grid` as #1163 is honest.
- The entry clamp is tied to `BoxStyle::settled`. An app's own `NodeStyle`, `taffy::Style`, or a `BoxStyle` passed
  without `settled()` skips it. (Plausible.)

## Holding

- `depth::` extent tests 5/5, `chrome_layout` 10/10 and `taffy_fixtures` (bit-identical) all pass in release.
- The reviewer could not get past these guards: grid track sums, gap × count, baselines, percentages ≤ 1, calc, and
  the overflow union.
- `Stats::saturated` is counted only on the cold path.
- The referee is independent. Its gap is coverage.

Failure classes probed: 63, 11, 26, 28, 5, 50, 58.
