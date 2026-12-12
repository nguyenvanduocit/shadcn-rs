# SCROLL-OVERFLOW-RANGE round 4 verification

## Round 2 class 35 finding — FIXED

I reran the original 777 px injection against a 50 px leaf in a 100 px scroller. Both runs used the actual seeded referee, `Oracle::expected_layout`.

| Callback output | Placed leaf width | Reported leaf right edge | Expected parent right edge |
|---|---:|---:|---:|
| Control | 50 px | 50 px | 50 px |
| Fabricated edge | 50 px | 777 px | 50 px |

The same injection gave an expected parent edge of 777 px in round 2. The permanent regression also corrupts the live and reference box trees together. It asserts that both expected edges are 50 px and that the seeded comparison rejects the broken tree. Both the control and mutation passed their assertions plain and with `GUI_COLD_CHECK=1`. [Seeded regression](../../crates/gui/tests/flex_rows.rs#L656)

## Six-adapter check

I traced each adapter's expected leaf overflow to the fixture content it measures. The common leaf branch takes the placed content-box dimensions, removes the scrollbar gutter, and calls the supplied content model. It constructs a fresh rectangle from the measurement, padding, direction and padding-box dimensions. Shared leaf sizing remains permitted by D423. [Leaf branch](../../crates/gui/tests/common/scrollable_overflow.rs#L141) · [Seeded oracle](../../crates/gui/tests/common/oracle.rs#L285)

| Adapter | Source of expected content |
|---|---|
| Block | The oracle node’s stored text and `Text::content`. [block.rs](../../crates/gui/tests/block.rs#L574) |
| Flex columns | The stored fixture context and `Text::content`. [flex_columns.rs](../../crates/gui/tests/flex_columns.rs#L336) |
| Flex rows | The stored fixture context and `Text::content`. [flex_rows.rs](../../crates/gui/tests/flex_rows.rs#L589) |
| Flex wrap | The stored fixture context and `Text::content`. [flex_wrap.rs](../../crates/gui/tests/flex_wrap.rs#L413) |
| Grid rows | The stored fixture context and `Text::content`. [grid_rows.rs](../../crates/gui/tests/grid_rows.rs#L548) |
| Taffy fixtures | The node’s Ahem context and `Ahem::content`, used by both the fixture comparison and the Chrome mutation test. [taffy_fixtures.rs](../../crates/gui/tests/taffy_fixtures.rs#L591) |

## Issue 1099 — FIXED

The engine clamps the leaf size first. During final layout, if the resulting content space differs from the measurement constraints, it calls the measurer again and uses the returned content size for overflow. The second measurement affects the overflow edges only. The floor on each edge is the placed size minus borders and scrollbar gutters. Typed stretch and local republication apply that same floor to the retained content edges. The scoped production change implements D424. [Final measurement and output](../../crates/gui/src/layout/engine/leaf.rs#L296) · [Padding-box floor](../../crates/gui/src/layout/engine/leaf.rs#L346) · [Typed placement](../../crates/gui/src/layout/engine/typed.rs#L2065) · [Republication](../../crates/gui/src/layout/engine/mod.rs#L1533)

The isolated regression placed the leaf at 60 px wide despite its 56 px longest word. The right edge reached 60 px, and the three text lines still reached 60 px vertically in the 30 px high box. The typed stretch regression produced bottom edges of 40, 20 and 35 px for placed heights of 40, 15 and 35 px. Both previously failing block tests also passed. [Clamped-width regression](../../crates/gui/tests/block.rs#L652) · [Stretch regression](../../crates/gui/tests/typed_layout.rs#L294)

All six filtered tests passed plain and with `GUI_COLD_CHECK=1`, including the block flow generator and the two-containing-block-widths positioned edit. I removed the temporary repro after both runs.

**Verdict: PASS**
