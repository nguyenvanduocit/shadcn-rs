# IMA-EDGE r1

Started at `e1d9451f`. K0 ran on `c22f0463`. D440 and the measure-bound research note §§4–5 govern
the pass counters. A cache hit contributes no new proposal. The inline
component is the projected `Limit` (ADR-0052 §1), including whether a
finite value is exact or a limit. A percentage basis is a separate field.

## K0 stop for the architect

**D440 revisit 1 fires.** A flex row receives one inline size. When the
available height changes from open to definite, its column-wrap item
needs two different flexed widths *and* the intrinsic traversal. With
the §4.2 counting rule the row has `(W,Q)=(1,2)` and the item has
`(3,4)`. E1 fails at `3 > 1 + 1`. E2 holds at equality. Neither a
baseline nor a repeated cache key is involved. No constants were raised.

The [Chrome control](../../crates/gui/tests/typed_layout/edge_chrome.html)
and `edge_flex_auto_basis_and_definite_height` reproduce the flex-row →
column-wrap failure class without typed layout. The outer flex column
has a row with an auto basis and a 60px sibling. Both may shrink to zero.
Inside that row the wrap and a 40px filler grow equally. The wrap is
100% tall. Its three items are 40px wide. The first gets its entire
height from 50% top padding, the others are 40px tall.

| Outer size | Row height | Sibling height | Wrap width | Padding | Filler width |
| --- | ---: | ---: | ---: | ---: | ---: |
| 160 × 105 | 70 | 35 | 100 | 50 | 60 |
| 140 × 105 | 69 | 36 | 90 | 45 | 50 |
| 160 × 180 | 120 | 60 | 80 | 40 | 80 |
| 140 × 180 | 115 | 60 | 70 | 35 | 70 |

Chromium 145.0.7632.109 headless and gui both gave these four rows.
The browser evidence is geometry. We infer the intermediate width from
the sibling's shrink share, independently of the final width. The last
two controls leave the row at its natural height.

1. [Flexbox §9.2](https://www.w3.org/TR/css-flexbox-1/#algo-main-item)
   sizes the auto basis. At 160px, with height open, the wrapping
   column contributes 40px. Splitting the spare 80px gives each item
   80px. [§9.4](https://www.w3.org/TR/css-flexbox-1/#cross-sizing)
   sizes the line at that width. [§4.2](https://www.w3.org/TR/css-flexbox-1/#item-margins)
   resolves the padding against 80px, so the row needs 40 + 40 + 40 = 120px.
2. [§9.7](https://www.w3.org/TR/css-flexbox-1/#resolve-flexible-lengths)
   shrinks proportionally. The measured sibling height gives the row
   basis directly, `105 × 60 / 35 − 60 = 120`. The provisional width
   was therefore `2 × (120 − 80) = 80`. Using the placed width of 100
   here would give a 130px basis and a 33.16px sibling.
3. The row's resulting 70px is [definite under §9.8](https://www.w3.org/TR/css-flexbox-1/#definite-sizes).
   The 100% now resolves. [§9.9.2](https://www.w3.org/TR/css-flexbox-1/#intrinsic-cross-sizes)
   needs new lines for the wrapping column's max-content cross size.
   Its contribution becomes 80px. Splitting the remaining 40px gives
   widths 100 and 60. The 50px padding confirms the second width.
4. At 140px the same calculation yields 70 and 90. Both widths vary
   with the row's inline proposal. At 160px, changing only outer height
   to 180 also changes the final contribution and width. A constant
   slot or keyword cannot stand for either function of the proposal.

The 160 × 105 trace has exactly these counted parent runs and children.

| Row run | Wrap run | Returned value |
| --- | --- | --- |
| V(160, open) | I(open) | 40 wide |
| V(160, open) | V(80, open) | 120 tall |
| L(160, 70) | I(70) | 80 wide |
| L(160, 70) | L(100, 70) | 100 × 70 |

The final run needs the height-dependent contribution to flex the items
and the resulting allocation to lay them out. The first pass already
uses an indefinite block probe. The two intrinsic traversals share a
single inline component. Counting them costs one width in total. Even
one flexed width per **run** need not be one per **inline size**.

Blink's `references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:904,950,1552–1586,1917,2889–2915`
shows the intrinsic query, layout for the basis, layout for line sizing,
placement and the block-dependent column-wrap line traversal. In gui
see `row.rs:638–718,997–1049`, `flex.rs:1069–1125` and
`intrinsic.rs:634–671`. The architect needs to decide how E1 accounts
for this transfer from block size to inline size before it becomes a
refusal rule.

## Prior art

Taffy counts calls at the leaf through 100 wrappers and exercises distinct
intrinsic and final widths in `references/taffy/tests/hand_written/caching.rs:9–68`.
Blink checks actual cache results in
`references/chromium/third_party/blink/renderer/core/layout/layout_result_caching_test.cc:41–48`.
Its `flex/flex_layout_algorithm.cc:1599–1609` reads the ascent from the
line-sizing result. Compose rejects a second measure in
`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/MeasurePassDelegate.kt:539–545`.
The local question is how many distinct child proposals one pass can
create when a parent has several legal inputs.

## Counter and referee

The test observer starts a run on a size or placement miss, including
hidden placement, and at entry to the column-wrap intrinsic traversal.
`Trace::sync` resets the counts on a new pass. An untouched node reads
zero. The caller scope follows workers and restores the previous
proposal on return. Width-only callers remain visible for attribution.
No production sizing or cache policy changed.

The referee in `typed_layout/edge.rs` uses the generated description
and the executed proposals. It compares its independently counted
`(W,Q)` with the observer at each node. The import test covers this
module. These are the **K0 hypotheses** from the schedules, fixed
before the sweep. The counterexample prevents adopting them as a cap.

| Parent | k_w | k_q | Reason for the report value |
| --- | ---: | ---: | --- |
| Typed row | 1 | 1 | ADR-0027 line, one fixed slot and a natural cross probe, `typed.rs:1262–1277,1408–1424,1526–1541` |
| Typed column | 1 | 1 | ADR-0027 line, cross limit and open main-axis first probe, `typed.rs:1408–1424,1481–1511` |
| Stack | 0 | 0 | ADR-0027 stack, a sizing or matching child receives one propagated proposal, `typed.rs:1849–1928` |
| Block and flow root | 1 | 0 | CSS 2 §10.3, one shrink-to-fit resolution or flow allocation, `block.rs:1132,1349–1355` |
| Inline | 1 | 1 | CSS 2 §10.3.9, fit-content object probe followed by placement, `inline.rs:223–341` |
| Flex row, including wrap | 1 | 1 | Flexbox §§9.2–9.4, one basis width and one hypothetical cross probe, `row.rs:638–718,997–1049`, `flex.rs:1800–1875` |
| Flex column, including wrap | 1 | 2 | Flexbox §§4.5, 9.2, 9.9.2, one contribution width plus basis and automatic minimum probes, `flex.rs:1001–1150`, `intrinsic.rs:634–671` |
| Grid variants | 2 | 2 | Grid §12, min and max contributions, `grid.rs:1004–1038,1151–1217,1513` |
| Leaf, hidden | 0 | 0 | No child sizing probes, hidden placement propagates once, `mod.rs:2412–2424` |

### Sweep

Each mode ran 674 seeds × 4 schedules × (initial state + 24 edits).
All 67,400 state checks per mode completed. Each of the fresh and live
trees supplied 4,820,500 edge observations per mode. The usual layout,
model, cold rebuild and schedule checks passed. E1 and E2 were reports.

| Tree per mode | E1 | E2 | Both | Unique flagged occurrences |
| --- | ---: | ---: | ---: | ---: |
| Fresh | 1,492 | 2,852 | 332 | 4,012 |
| Live | 3,384 | 2,848 | 288 | 5,944 |
| Of live, parent had zero runs | 3,172 | 2,500 | 232 | 5,440 |

[Complete K0 report](ima-edge-k0.tsv) contains all 9,956 occurrences
per mode in 1,026 groups. The plain and cold groups agree, including
the lists. Each listed state occurred on all four schedules. Steps use
`i` for initial and 0–23 for edits. Paths are zero-based child indices.
The two lists give `caller→question[width,height]` in completion order.
The left side of each arrow in the child list identifies the active
run. A repeated caller shows what it requested together. `root` marks
no active sizing caller. A dash in place of a list means no counted run.
I, V, B, L and H mean intrinsic, vertical, both, placement and hidden.
Each tuple contains inline, block, parent width, parent height and
five flags (content sizing, definite width, definite height, top and
bottom margin collapse). `=v/a` gives known and available, `<a` only
available, `U` max-content, `min` min-content and `-` absent.

A second question for the architect concerns retained verification.
The live tree can replay inputs at a local root before its structural
parent runs (`mod.rs:1800–1819,2070,2200–2269`). For example 250,
edit 4, path `1.1` has no parent run. The child replays B and L.
The structural E2 limit is one. There is no parent run asking twice
on that edge. The report keeps these cases separate from fresh misses
and includes them in the totals. The CSS witness above is a fresh tree.

### Named seeds

| Seed | Initial pass under the current projection |
| --- | --- |
| 2000001 | At `5.1.0.0` the flex column passes 60 and 158 to V, with B and L at 40 × 40. `(2,2)→(3,4)`. At `15.2.1.0` the other flex column asks V(44), B(44,96), V(112), L(112,96). `(2,2)→(2,4)`. Both pass. The later stack → column-wrap flags at `15.0` include a new I traversal. |
| 3000000 | Grid `10.0` takes the open and 80 probes, then open with parent height 24, 24 and placement at 24. `(1,3)→(1,5)`. Leaf `13.1` returns heights 21, 20, 5 then 5. Columns `20.3.0` and `21.2.1` see open/104/52 and open/156/78 before placement. The baseline parents pass down the percentage heights. No fresh failures. |
| 45 | Column → ratio leaf `17.46.2` at inline limit 10. B(open), B(98), L(70) give 49 × 98, 49 × 98, 49 × 70. `(1,2)→(1,3)` passes. |
| 250 | Column → tall leaf `25.1.1` at inline limit 0. B(open), B(50), L(0) give 42 × 60, 84 × 50, 126 × 0. The earlier 0.0001999996 measure is absent on this HEAD. `(1,2)→(1,3)` passes. |
| 25 | Nested wrapping columns at `37.2.0` fail both laws. `(2,4)→(4,11)` exceeds (3,9). I(open) sends the 203 probes, B(≤0, open) sends the 100 probes and L(≤0,77.5) the 155 probes. Each asks V at open and min-content. The child also runs three I traversals, B and L. All 100 fresh states flag this edge. |

The five seeds also ran `IMA_REPORT=1` with all 24 edits on four
schedules plain and cold. R3 saw zero unequal merges, zero repeated
measures and zero second layouts across those 500 states per mode.
The full sweep above checked the edge report and regular generator
oracles. The separate fresh-subtree R3 replay covered the five seeds.

### Reproduction and failure classes

```sh
export SHADCN_RS_AGENT=IMA-EDGE
cargo test --locked -p gui --features testing --test typed_layout -- edge_ ima_trace_referee_imports
IMA_EDGE=1 TYPED_SEEDS=300 TYPED_STEPS=24 cargo test --locked -p gui --features testing --test typed_layout -- typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit --exact --nocapture
```

Repeat with `GUI_COLD_CHECK=1`. The recorded sweep used disjoint
`TYPED_SHARD=0/8` through `7/8`. For the named replay use
`IMA_REPORT=1` and shards 25, 45, 250, 451 and 525 of 674.

All three failure tests first failed against a referee returning no
fault. Both depth assertions failed at 3 and the generated column
mutation escaped. With the referee, all five filtered tests passed
plain and cold, including the import check and Chrome case.

* Widths 1, 2, 4 distinct at levels 1, 2, 3 fail E1 on level 3.
* At one width, literal `h,h+1` from each incoming height overlaps,
  giving 1, 2, 3, 4 distinct heights. This is a passing control.
  Disjoint adjacent pairs starting at twice the incoming height give
  1, 2, 4, 8 and fail E2 on edge 3. The test covers both through depth 5.
* Removing the typed column's open probe allowance produces E2 on a
  generated edge that passes with the original table.

### Scoped checks

`SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` on the nine paths below
exited 0 at `c22f0463`, including gui Clippy on all targets. The
testing-feature Clippy check of `typed_layout` also passed with
`-D warnings`. The scoreboard printed its existing engine-debt
warning (38 open) and no saved Vega verdict. No verdict was run.
An independent recount of the TSV verified unique tree/seed/state/path
keys and both question-list lengths against Q for all 1,026 groups.

### Disposition

Stopped at K0 per the brief. #1127 and #1133 stay open pending the
architect. No K1 sizing changes, K2 engine fault, K3 model removal,
ADR edit, release cap, chain matrix, benchmark or downstream gate run
is claimed. The depth failures above exercise the referee only.

### Merge paths after a ruling

* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`

contract-tests: typed_layout::{edge_doubling_widths,edge_doubling_heights,edge_referee_catches_a_missing_column_probe,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}

## r1 after K0 — D442 and D443

**K1 stopped on positive slopes.** See architect issue #1137 and
[the edge report](ima-edge-r5.tsv). The two independent tests each
stop at their first failure. The ordered-pair test passed its first
six pairs and stopped at typed row → wrapping column. The random
generator stopped at seed 0. No constants, samples or tolerances were
changed in response. All four schedules agreed at all four depths.
Plain and `GUI_COLD_CHECK=1` produced identical reports.

### What ran

`typed_layout/depth.rs` builds the first 8, 16, 32 and 64 layers of
one outer-to-inner sequence. It keeps the same 28 × 20 word beside
the main child and at the bottom. The generator covers the three
typed kinds, ten CSS kinds, ratio, baseline and a percentage-height
child. It varies the slots, gaps, padding and alignment. The two
drivers enumerate 16 × 16 ordered pairs and the existing 674 seeds.
Those are the planned ranges. The runs stopped as described above.

D420's `ima::complexity` takes the number of observer requests,
including hits, against the real node counts 17, 33, 65 and 129.
K0's W and Q remain diagnostic. They do not gate these chains.
The total number of trace requests matched `Stats.calls` in every
reported sample.

| Chain | Depth | Requests | Misses | Leaf measures | Root width × height |
| --- | ---: | ---: | ---: | ---: | --- |
| Row / column-wrap | 8 | 202 | 66 | 29 | 140 × 100 |
| | 16 | 434 | 138 | 57 | 252 × 180 |
| | 32 | 1,308 | 373 | 132 | 400 × 340 |
| | 64 | 2,684 | 757 | 276 | 400 × 660 |
| Seed 0 | 8 | 151 | 57 | 29 | 148 × 150 |
| | 16 | 277 | 123 | 64 | 400 × 254 |
| | 32 | 628 | 242 | 117 | 400 × 276 |
| | 64 | 1,506 | 526 | 235 | 400 × 276 |

| Chain | Per-node slope | Marginal slope | Requests per added node over the three intervals |
| --- | ---: | ---: | --- |
| Row / column-wrap | +0.02317275 | +0.13206845 | 14.5, 27.3125, 21.5 |
| Seed 0 | +0.00212072 | +0.15550595 | 7.875, 10.96875, 13.71875 |

### Where the work changes

**Row / column-wrap.** Each typed row has a fill and a hugging
word. Each wrapping column contains the next row and the same word.
The natural width is `28 × (depth / 2 + 1)`, so 400px first binds
between depths 16 and 32. At level 5 in the 16-deep tree the column
gets a single concrete width, 168, alongside the intrinsic pair and
runs six times. In the 32-deep tree the same level sees both its
natural 392 and allocated 316. The extra three runs are the open
height and two 300px proposals with different percentage bases.
At level 5 → 6 the column's six requests lead to 24 requests to the
row at depth 16. This becomes 9 → 36 at depths 32 and 64. The row
itself runs three and five counted questions, respectively. The
profile repeats down the chain. This is a change of workload when
the width limit binds. It does not by itself establish exponential work.

The same 8/16/32/64 prefixes, changing only the outer limit, give
two affine controls. The 80px limit gives 276, 620, 1,308 and 2,684
requests, or 21.5 per added node. The 1,024px limit gives 202, 434,
898 and 1,826, or 14.5 per added node. Both slopes return zero for
both controls. The 400px gate remains red.

**Seed 0.** The later layers add a different mix of algorithms.
At level 55 → 56, ratio flex column → column-wrap, counted work goes
from (2,5) to (5,9). The ratio parent receives widths 388 and 94.
For each it sends a pair of V probes at open and min-content block
limits. It also sends I at open and 158, two B probes and a placement.
Level 56 → 57 goes back to (4,7). The 80px control gives the same
request series as 400px. At 1,024px it is 151, 250, 601 and 1,479
with marginal slope +0.19568452. The alternating pair's width change
does not explain this second failure.

The [TSV](ima-edge-r5.tsv) covers all 240 main edges of these eight
trees. Levels start at zero. The three six-element profiles give
requests and runs for intrinsic, measure and placement in that order.
The final two columns use the K0 list notation above. Summing the
requests of every parent, every side label and the last main child
reproduces all eight totals. Every adjacent pair of rows agrees on
the shared node's counts and list.

### Chrome control

[depth_chrome.html](../../crates/gui/tests/typed_layout/depth_chrome.html)
renders both chains. The CSS equivalent for the row uses ADR-0027's
zero-minimum fill and a nonflexing 28px word. The inner row takes the
column width with the hugging word as its floor. In Chromium
145.0.7632.109 headless, all 244 boxes of the alternating pair agreed
with gui at 400px, within one LayoutUnit plus 0.001px. At 1,024px
the four Chrome root widths were 140, 252, 476 and 924. At 80px
they were all 80.

Seed 0's CSS translation uses overlapping grid cells and absolute
matching children for the typed stacks. All four root boxes and
every box at depths 8 and 16 agree. At depths 32 and 64, 30 of 65
and 94 of 129 boxes differ. The first difference in each is the
block at level 13 beneath the fr grid, width 152 in gui and 124 in
Chrome. The mixed CSS translation is a partial control. It cannot
establish parity of internal allocations in those deeper prefixes.

With `#time` the fixture times attaching and forcing layout of
12 freshly built trees. Medians over seven batches per depth after warm-up on
the same 10-core Mac (one-minute load 3.99) gave 0.6, 1.1, 3.0
and 6.2ms for the pair and 0.6, 1.2, 2.6 and 5.2ms for seed 0.
These are browser timings, with DOM and style work included.
They cannot be compared numerically to gui request counts.

### Failure classes and reproduction

Before the built-in mutations were wired up, both detection tests
went red with 9, 19, 29 and 39 requests at depths 2, 4, 6 and 8.
`trace::branch` dispatches both questions through the actual child
layout path. Literal h and h+1 overlap across runs, so the height
mutation yields 7, 21, 43 and 73 requests, marginal slope +2.
The 2w and 2w+1 mutation yields 7, 31, 127 and 511, slope +45.
Both are caught by depth 8 on all four schedules. D420's extra
question per 16 levels still trips the referee at +0.00558036.
All three detection tests pass plain and cold. The two unmutated
chain tests intentionally keep their failing assertions visible.

```sh
export SHADCN_RS_AGENT=IMA-EDGE IMA_REPORT=1
cargo test --locked -p gui --features testing --test typed_layout -- depth:: ima_trace_variant_extra_question_per_sixteen_levels --test-threads=1 --nocapture
GUI_COLD_CHECK=1 cargo test --locked -p gui --features testing --test typed_layout -- depth:: ima_trace_variant_extra_question_per_sixteen_levels --test-threads=1 --nocapture
```

The architect needs to rule on how R5 distinguishes a transition
between two linear costs and changes in the mix of layers from
growth that compounds. K2 and K3, the ADR changes and downstream
acceptance gates remain pending. #1127 and #1133 stay open because
the seeded run stopped before those seeds. No user-facing protocol
is defined in gui yet. #1138 assigns the future public integration
to PROTO-CORE, as ADR-0052 §16 schedules the trait and context there.
The internal D443 guard and its budget remain with IMA-EDGE.

Scoped `SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` on the twelve paths
below passed, including gui Clippy on all targets. The additional
`cargo clippy --locked -p gui --test typed_layout --features testing -- -D warnings`
passed. The scoreboard reported 40 open engine issues and no saved
Vega verdict. The scoped check does not run the two red R5 tests.

### r1 paths held for review

* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-r5.tsv`

contract-tests: typed_layout::{depth::ordered_pairs,depth::seeded_prefixes,depth::catches_branching_height,depth::catches_branching_width,ima_trace_variant_extra_question_per_sixteen_levels,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}

## r1 after D444 — K1 stopped for the architect

At `8696f37d`, both original #1137 examples pass the block rule.
Both drivers found other growth. I filed #1140 and #1141 with the
architect and stopped at the first failure in each driver. The pair
driver reached 16 of 256 pairs (15 passed). The seed driver reached
42 of 674 seeds (0–40 passed). All four schedules agreed, plain and
with `GUI_COLD_CHECK=1`. Both regression assertions remain red.

### Rule and results

[depth.rs](../../crates/gui/tests/typed_layout/depth.rs) repeats one
16-level block five times above a word. Block 0 warms up the chain.
The observer counts requests to the 16 main nodes of each block,
including cache hits. Side labels and the bottom word are outside
the block. Only increases from 2 to 3 or 3 to 4 at MaxContent or 0
fail the test. No fit or tolerance is applied.

| Main path | MaxContent, blocks 0–4 | 0 px, blocks 0–4 | 400 px, report only |
| --- | --- | --- | --- |
| Typed row → column-wrap | 207, 240, 240, 240, 240 | 290, 360, 360, 360, 360 | 290, 360, 360, 360, 360 |
| Seed 0 | 121, 148, 148, 148, 148 | 135, 148, 148, 148, 148 | 135, 148, 148, 148, 148 |
| Typed row → Percent | 180, 440, 696, 952, 1208 | 179, 440, 696, 952, 1208 | 179, 440, 696, 952, 1208 |
| Seed 41 | 208, 308, 313, 313, 321 | 232, 413, 418, 418, 402 | 232, 413, 418, 418, 402 |

[Block traces](ima-edge-blocks.tsv) give the per-level profile and
K0 question list for each failure and both controls. Levels and
positions start at zero. Block 2 starts at level 32. Each profile
pairs requests and executions for intrinsic, measure and layout,
in that order. W and Q remain diagnostic. All 560 lists match Q
and agree between plain and cold. For each adjacent pair I checked
that the child list on one edge is the parent list on the next.
The TSV records each node once. Lines 2–161 show the column-wrap
control settling at (6, 24) × 8 and (9, 36) × 8. Lines 162–321 show
seed 0.

### #1140 — percentage heights accumulate through typed rows

See lines 322–481. Each stretched typed row gives a fill slot to
a CSS flex row. Its first child has 50% height. The open measurement
and the 20px side word give the flex row a 20px line. It asks its
first child for the baseline at the resolved size
(`row.rs:1298–1305`). An exact height in the typed row passes through
to the stretched fill child (`typed.rs:1262–1276,1534–1549`). At the
next percentage edge the 20px question produces 10px, the 10px
question produces 5px, and so on. The lists show the open probe,
20, 10, 5, 2.5 and progressively smaller distinct heights at one width.

W stays 1. Every position adds eight executed measurements per block.
At levels 32, 48 and 64 the typed row's Q is 18, 26 and 34. Requests
are 53, 77 and 101 because each step also adds 16 intrinsic hits.
The adjacent CSS row receives 20, 28 and 36 requests. Eight pairs
therefore add 8 × (24 + 8) = 256 requests in each transition, even
at zero outer width.

### #1141 — seed 41 changes widths on the ratio → auto/fr grid edge

Compare lines 541–543 and 557–559 (levels 59–61 and 75–77).
In block 3 the ratio column at position 11 receives 5062 available
then 5062 exact. In block 4 it receives 122 available then 256 exact
at height 128. The auto/fr grid at position 12 executes V at 122
with open and min-content heights. It then executes both again at
256, with the same 122 × 108 answers. W rises from 2 to 3 and Q
from 4 to 6. Two former hits become runs within its 13 requests.
The next grid at position 13 receives four more intrinsic requests
and four more measures, all hits. Its profile changes from
`[14,1,9,3,1,1]` to `[18,1,13,3,1,1]`. Those eight requests account
for the entire increase. No other position increases Q.

### Referee and reproduction

With the growth predicate disabled, all four mutation tests failed
in both regimes. With D444 enabled they caught all four mutations
on every schedule, plain and cold. The mutations send real requests
down an alternating row/column chain. The branching cases fork once
per block to bound the size of the failing example.

| Mutation | MaxContent, blocks 2–4 | 0 px, blocks 2–4 |
| --- | --- | --- |
| +1 per 16 levels | 64, 80, 96 | 48, 64, 80 |
| h and h+1 | 81, 98, 115 | 81, 98, 115 |
| 2w and 2w+1 | 140, 264, 512 | 124, 248, 496 |
| +1 per same-kind ancestor | 336, 464, 592 | 320, 448, 576 |

The retained 400px control matches all 244 boxes from Chromium
145.0.7632.109 on all four schedules in both modes. The captured
geometry is in `depth_pair.chrome`. To reproduce the failures and
controls, run the filtered test with and without `GUI_COLD_CHECK=1`.

```sh
SHADCN_RS_AGENT=IMA-EDGE RUST_MIN_STACK=33554432 IMA_REPORT=1 \
  cargo test --locked -p gui --features testing --test typed_layout \
  depth:: -- --nocapture --test-threads=1
```

The stop precedes the #1139 pure-CSS comparison, K2, K3 and the
remaining acceptance gates, including the performance budgets.
#1127, #1133 and #1137 await green drivers. #1138 retains the
future public integration. The earlier prefix TSV above is historical.

Scoped `SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` passed on the paths
below, including gui Clippy on all targets. Testing-feature Clippy on
`typed_layout` also passed with warnings denied. These checks do not
run the two red drivers. The scoreboard warned of 42 open engine
issues and lacked a saved Vega verdict. The existing 148 additions to
`measures.tsv` are preserved in full, including the final empty field
that `git diff --check` flags as trailing whitespace.

### r1 merge paths after D444 (held pending the architect)

* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`

contract-tests: typed_layout::{depth::ordered_pairs,depth::seeded_blocks,depth::catches_branching_height,depth::catches_branching_width,depth::catches_extra_per_block,depth::catches_extra_per_same_kind_ancestor,depth::row_column_wrap_matches_chrome,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}

## r1 after D445 — K1b stop at #1142 and #1143

On `8696f37d` the six-block driver passed the two reported cases.
I resolved #1140 and #1141. The next failures are a flex row over
a wrapping row (#1142) and seed 68 (#1143). Both were filed with
the architect. The test still rejects both. The first 53 pairs
and seeds 0 through 67 passed. The two drivers reached **54/256
pairs and 69/674 seeds** before the required stop. All four
schedules gave the same block totals, plain and cold.

### Change and focused checks

* `Request` carries baseline demand alongside the Taffy proposal.
  The mode bit lives next to the read mask in `Identity`. `Key`
  remains 24 bytes. Verification replays the original demand.
  Placements keep their lines. A size-only caller receives no lines
  even on a placement hit. Leaf height reads that only affect the
  baseline are disabled on that path.
* `row.rs:1287` and `flex.rs:490` return the measured size before the
  baseline probe when there is no demand. The typed line skips
  assigned axes and asks for a contributing baseline only when
  requested (`typed.rs:1644–1657`). The baseline alignment pass
  requests lines explicitly (`flex.rs:1964–2008`).
* Yoga checks the presence of baseline alignment in
  `references/yoga/yoga/algorithm/Baseline.cpp:61–76`. Flutter caches a
  baseline by constraint and line in
  `references/flutter/packages/flutter/lib/src/rendering/box.dart:1077–1097`.
  Blink guards the ascent calculation in
  `references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:1599–1609`.
  The geometry checks follow Yoga's `tests/YGBaselineFuncTest.cpp:17–38`
  and Taffy's `tests/hand_written/baseline.rs:27–45`.
* Before the fix, `percentage_height_needs_no_eager_baseline` failed
  in both regimes with the six-block rule. `alignment_requires_baseline_demand`
  also failed while the mutation did nothing. The new
  [Chrome 145 fixture](../../crates/gui/tests/chrome_layout/engine/baseline_percent.html)
  places the 40px inner flex row at y = 10. Its first child is 50% tall
  and the other stretches to 40px. The working implementation matches all
  five boxes. Clearing demand at the aligning parent is caught by both
  the fresh tree and the saved Chrome boxes on all four schedules.
* The four original mutations are still rejected. For blocks 2–4 at
  MaxContent and zero respectively, the extra question per 16 levels
  gives 64/80/96 and 48/64/80, per same-kind ancestor 336/464/592 and
  320/448/576, branching width 140/264/512 and 124/248/496, and
  branching height 81/98/115 in both.
* The filtered baseline checks, including the centred-line, boundary
  edit and one-layout regressions, passed plain and cold. The 244
  original Chrome boxes, exact B after placement and the small
  `ima_trace_seeded_model_report` passed in both modes.

### Observations

The [D445 traces](ima-edge-d445.tsv) contain 672 main-path nodes.
Each list length equals Q. Plain and cold traces agree. The column
definitions are the same as in the D444 report. The six entries in
each cell below run from block 0 to block 5. Only 2 → 3 and 3 → 4
are gated.

| Case | MaxContent | 0 px | 400 px, diagnostic |
| --- | --- | --- | --- |
| #1140 typed row / Percent | 75,80,80,80,80,80 | 74,80,80,80,80,80 | 74,80,80,80,80,80 |
| #1141 seed 41 | 208,308,313,313,313,321 | 232,413,418,418,418,402 | 232,413,418,418,418,402 |
| Typed row / column-wrap | 138,152,152,152,152,152 | 158,184,184,184,184,184 | 158,184,184,184,184,184 |
| Seed 0 | 136,172,172,172,172,172 | 146,172,172,172,172,172 | 146,172,172,172,172,172 |
| #1142 flex row / row-wrap | 151,168,168,168,168,168 | 259,648,1032,1416,1800,2184 | 259,648,1032,1416,1800,2184 |
| #1143 seed 68 | 262,402,402,402,408,408 | 334,402,402,402,408,408 | 334,402,402,402,408,408 |

**#1140 and #1141.** Lines 2–193 show one open B and the final L
at inner levels of the percentage chain, with Q = 2. Previously
the gated totals were 696, 952 and 1208. Lines 194–385 show that
seed 41's changes to 321 and 402 occur only in block 5.

**#1142.** Lines 386–481 show an independent source of new heights.
The wrapping row's layout at level 1 sends V at available height 980
before laying out level 2 at 960. Its single-line child forwards the
980 limit. The wrapping row at level 3 adds a 960 limit and lays out
its child at 940. This repeats. See the hypothetical cross probes
in `flex.rs:1799–1898` and `row.rs:997–1049`.
At levels 32, 48 and 64, W remains 1 and Q rises 18 → 26 → 34.
Each position adds eight actual V runs and sixteen intrinsic hits,
or 384 requests per block. The height answers at a given level are
equal. The chain has no baseline alignment.

**#1143.** Lines 482–673 show the other increase. Compare levels
49–51 and 65–67. The baseline row at 49 answers both min-content
and open probes with height 158. At 65 it answers 112 and 126.
The two resolved baseline proposals now pass different parent
heights, 96 and 110, to the wrapping column. Its W stays 2 and Q
rises 10 → 12 within the same 42 requests. The typed column below
it receives one more intrinsic hit and five more measure hits.
Its profile changes from `[7,1,24,3,1,1]` to `[8,1,29,3,1,1]`.
This accounts for all six extra requests in block 4.

**Chrome control.** The filtered `depth::` command above with
`IMA_REPORT=1` prints preorder rectangles for each failing regime.
Open [the browser control](../../crates/gui/tests/typed_layout/depth_chrome.html)
with `?case=d445&width=0` or `?case=d445&width=max`. The two arrays
are the alternating pair and seed 68. Chromium 145.0.7632.109
matched all 193 rectangles per failure, 579 in total. The roots
were 1372 × 980, 588 × 312 and 376 × 312. A CSS max-width of zero
would cap the root itself. The control uses a zero-width containing
block and fit-content so that the min-content floor survives.
This checks geometry. It does not measure browser query counts.

### Remaining work at the stop

The failures block #1137, #1127 and #1133. The separate #1139
pure-CSS check, K2, K3, the broader correctness runs and final
performance comparison remain pending. Before editing I retained
the release benchmark on the agent build volume as
`layout_bench-ima-d445-before`. With `GUI_LAYOUT_THREADS=1`,
`5000 measure` reported 145,005 misses and 60,000 leaf measures on
each schedule. No post-change budget claim is made.

One remaining D445 limitation is the general grid adapter.
When a grid itself must supply a line, its dry alignment pass
currently requests lines on all final cells. Taffy selects the
contributor after alignment. Restricting demand to that contributor
still needs verification before handoff for review.

Scoped `SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` passed for the
30 paths below. Both gui all-target Clippy and testing-feature
Clippy for `typed_layout` passed with warnings denied. The scoreboard
warned about 42 open architectural or systemic issues and had no
saved Vega verdict. The scoped check does not run the two red drivers.

### r1 merge paths after D445 (held for the architect)

The 148 existing rows in `docs/m10/measures.tsv` remain intact,
including the empty final fields.

* `crates/gui/src/layout/engine/block.rs`
* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/flex.rs`
* `crates/gui/src/layout/engine/grid.rs`
* `crates/gui/src/layout/engine/inline.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/leaf.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/position_tests.rs`
* `crates/gui/src/layout/engine/reads.rs`
* `crates/gui/src/layout/engine/row.rs`
* `crates/gui/src/layout/engine/stack.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/src/layout/engine/typed.rs`
* `crates/gui/src/layout/engine/typed/tests.rs`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.html`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `crates/gui/tests/typed_layout/ima.rs`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-d445.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`

contract-tests: typed_layout::{depth::ordered_pairs,depth::seeded_blocks,depth::percentage_height_needs_no_eager_baseline,depth::seed_41_keeps_the_leaf_boundary_outside_the_gate,depth::alignment_requires_baseline_demand,depth::catches_branching_height,depth::catches_branching_width,depth::catches_extra_per_block,depth::catches_extra_per_same_kind_ancestor,depth::row_column_wrap_matches_chrome,keys::centred_line_reads_height,keys::after_layout,baseline_after_stretch_uses_the_resolved_line_height,issue_1084_baseline_rows_lay_each_node_out_once,a_boundary_whose_baseline_moves_moves_what_aligns_on_it,ima_trace_seeded_model_report,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}

## r1 after D446 — K1c, K2 and K3

**Blocked on #1145 at dd146806.** Both R5 drivers completed all cases and both failed. The architect has the
seven remaining results in a single batch. No request was dropped, no equality was relaxed and no failing
case was excluded. #1139, #1142 and #1143 are resolved. #1127, #1133 and #1137 await a passing R5.

### K1c and the sweep

`depth.rs` repeats 16 levels eight times over one word. It counts every request on the main path including
hits. Two or more strict increases from block 2 through block 6 fail the test. MaxContent and zero are pinned,
400 px is diagnostic. In **each** of plain and cold, 256 ordered pairs and 674 seeds ran at all three widths
on four schedules. All schedules and both modes agreed. Of 1,860 pinned combinations, 1,819 had no increase,
34 had one, and seven had two. There were ten failing combinations before fixing the height read.

[The sweep TSV](ima-edge-d446.tsv) contains the growing steps, including single rises, 400 px diagnostics,
the old failures, R3 comparisons and Chrome controls. A step lists the earlier and later questions at the
first differing edge within the two blocks. The level numbers in the table below also trace the extra
question back to its source above that edge. The table uses blocks 2–6, with counts per block.

| Cluster | New value, origin, key and consumer | Change or decision needed | Reproducer | Before → after |
| --- | --- | --- | --- | --- |
| #1142 FlexRow or Percent above RowWrap at zero | The wrapping row sends a different available height at each level. The row and flex cross-size probes retained LIMIT while forwarding 980, 960, … to a word. All answered 660 in the original trace. | Propagate the child's recorded LIMIT or record a local arithmetic read. | `forwarding_height_requires_a_reader`, `wrapped_column_reads_available_height` | 1032 1416 1800 2184 2568 → 120 120 120 120 120 |
| #1142 Baseline above RowWrap at zero | The same unused limit split the probes with line demand too. | Same fix, line demand preserved. | `ordered_pairs`, `alignment_requires_baseline_demand` | 1964 2668 3372 4076 4780 → 304 304 304 304 304 |
| #1143 seed 68, both pins | On Baseline to ColumnWrap two hypothetical heights both equal 158 at level 49 and split to 112 and 126 at level 65. The extra exact-height baseline question does not accumulate. | D446 counts strict rises over four steps. | `seed_68_one_step_is_not_accumulation` | D445 402 402 402 408 408 → 411 411 411 411 422 |
| Grid line demand | An ancestor asks the grid for its line. Passing the demand to every cell split the measured keys even when only cell 0 supplies the line. | Select the contributors in the first occupied row, otherwise its first item. | `grid_baseline_only_asks_contributors` | 9 cells → 1, same Chrome boxes |
| Cyclic grid percentage | A percentage-height cell with baseline alignment was selected even when an intrinsic or flexible row depended on its height. Taffy's placement excluded that cell. | Use the resolved spans and the first dependent row to exclude cyclic candidates. | `grid_baseline_percentage_depends_on_the_row` | Wrong contributor 1 → 0 on auto and fr rows. Fixed row remains 1. |
| #1145 ColumnWrap above FrGrid | Around level 27 the intrinsic wrap probe at the widest child and the divided track width differ by one float step, e.g. 6.030343e25 vs 6.0303426e25. The mandatory inline key keeps them apart. A vertical answer can coincide, but the grid uses both widths. | Architect to decide numeric domain. | `ordered_pairs` | Max 355 449 416 416 427 and zero 443 537 504 504 515, unchanged |
| #1145 FrGrid above ColumnWrap | The reverse order has the same split around level 26. The track solver uses the widths again in nested grids. | Same batch. | `ordered_pairs` | Both 361 449 416 416 427, unchanged |
| #1145 seed 8 | At level 44 ColumnWrap sends FlexColumn 13684456 vs 13684455. At level 48 AutoFrGrid sends FrGrid 13684402 vs 13684401 on the min/max probes. These widths determine track sizes. | Same batch. | `seeded_blocks` | Both 295 430 464 464 464 → 294 429 462 462 462 |
| #1145 seed 1000045 | At level 52 FrGrid to FrGrid the available inline size in Measure and exact inline size in Layout differ, 155655850000 vs 155655830000. The FlowRoot ratio descendant returns heights 25942640000 vs 25942639000. | Same batch. | `seeded_blocks` | Max 162 213 231 218 162, unchanged |

The first split on the alternating chains comes from `intrinsic.rs` calling `flex::column_wrap_width`
and the fractional track assignment in `grid.rs`. Sixty-four 1fr/2fr levels can multiply by 3 repeatedly
and then divide back down. The rounding difference disappears and reappears. Ignoring a one-step
difference would merge genuinely different geometry in seed 1000045.

The fixed seed 0 now has five counts of 174 under both pins. Seed 41 at zero has 374 448 448 448 448.
All four broken chains are rejected on the four schedules, including one extra question per block and per
same-kind ancestor, h/h+1 and 2w/2w+1. `ForwardIsRead` recreates #1142. Dropping demand when aligning by
baseline breaks the saved baseline control.

### Reads, demand and exact replay

`In::forwarded_height` transports the limit. `consume_limit` marks a local use such as column line breaking
or a stretch. Both fresh answers and hits propagate a child's LIMIT for a forwarded value, with the same
rule at the basis and cross probes. A substituted intrinsic keyword is independent. Block reads width,
grid defers the height read until needed and stack drops an overwritten height before its memo lookup.

The general grid keeps the proposals and cell IDs in its dry pass. Detailed placement gives the first occupied
row, so only the alignment group or the fallback contributor needs a line. The row offset is added once.
The pinned Taffy implementation excludes cyclic percentage
heights in `src/compute/grid/types/grid_item.rs:171–182` and selects the first participant in
`src/compute/grid/mod.rs:935–945`. Detailed placement omits the track kinds. For percentage candidates
only, the dry pass scans the declared track kinds once, using the resolved counts for implicit rows and
repetitions. The regression covers fixed, intrinsic, fractional, implicit, repeated and spanning rows.
The fixed grid uses its usual track calculation with line demand. An early separate dry path broke seed
1000149 at width zero. Its size-only answer was 99 and the fresh answer with demand was 0, for 25 states
on four schedules. `seed_1000149_replays_every_requested_field` now passes. Seed 625 edit 15 also exposed
9 vs 10 misses at grid child 10. Coverage was checked against the previous placement on one schedule.
Checking after placement in both paths fixes `batch_and_sequential_placement_agree_on_grid_boundary`.

K3 removes `ima::bounds`, the per-node source model and its equality assertion. The report checks one
layout, zero repeated projected questions and exact independent replay. K0 Q/W counts and E1/E2 TSV output
remain diagnostic. The transition count tests stay with IMA-GATES. ADR-0055 and ADR-0052 record the
new division of responsibility, including the rejection of a second distinct Solver proposal. Failure classes
50 and 62 describe the controls.

### Chrome 145 and CSS comparisons

* Chromium 145.0.7632.109 agreed with the 244 original boxes, baseline controls and all 257 boxes per tree
  of `depth_chrome.html?case=limits` for FlexRow/RowWrap and seed 68 at MaxContent, zero and 400.
  The replaced `cover-2206` case first filled 800×400. Answering its fit-content keyword from the
  intrinsic endpoints restored the natural 20×10. The Chrome goldens stayed unchanged.
* For #1145, `depth_chrome.html?case=d446&width=max` gives root width 24,801,700 in Chrome vs
  9.614314e31 in gui for both pair orders. At zero ColumnWrap/FrGrid matches all 257 boxes at 1820×1300
  **and still grows on internal probes**. The reverse order disagrees at zero. The translated seed 8 has
  widths 171172 and 2540 in Chrome vs 9976077000 in gui. Seed 1000045 at MaxContent gives 23726020 vs
  2.4816568e17. The TSV lists the differing box indices. Mixed typed translations are controls only.
* #1139 is a translation limit. The pure CSS reduction of seed 0 at levels 12–18 uses a 268 px grid,
  1fr/2fr and one in-flow 28×20 word in place of the typed stack. Chrome and gui agree on the first
  four boxes, including the 124 px block. Changing the row to typed Hug with the same 30 px minimum
  gives 152. Typed intrinsic sizing uses the clamped maximum for both endpoints, while CSS flex:none can
  overflow. Reproduce with `node crates/shadcn/verdict/layout.mjs --stdout engine/fr_wrap_1139`.
  The complete fixture also preserves the separate 50% height ratio descendant, 56×21 vs 84×42.
  That difference is filed as #1144 with RATIO.
* The five standard debug Taffy edit oracles passed plain and cold. The additional 500-seed release
  flex-wrap oracle differs from Taffy on 12 seeds across three schedules (#1146, IMA-INTRINSIC).
  Repeating with eager baselines and projection off gave the identical 36 differences. The independent
  unprojected replay of those edits in `wrapping_flex_replays_limit_reads` passed. The other four
  release oracles passed. No exception was added to the oracle.

### K2 and D443 measurements

The internal admission check uses the child's first answer slot and its D441 mask. Width → Size → Layout
may escalate on one projected proposal. The second distinct proposal is refused before lookup, including
on a warm hit. The per-pass run stamp is lazy and the child retains its first entry through escalations and
overflow. `finish` returns the fault with layout, child, both proposals and caller location for discarding the
run. Built-ins go directly through the engine's private view. `content_widths` uses the pair store without
consuming admission. Four calls produced one miss.

The first Solver control admitted two calls instead of one. Width and height branching, including
measure then layout, now fault at depth one in debug and release, plain and cold. The controls exercise the
real node cache under test or the testing feature. There is no public Solver dispatcher yet. #1138 remains
with PROTO-CORE for wiring the sealed boundary, the public context, fault publication and placement
discard. Publication through that future API remains untested.
Peer checks include Taffy `tests/hand_written/measure.rs:10–17`, Yoga `tests/YGMeasureTest.cpp:901–925`,
and Compose `InnerNodeCoordinator.kt:122–127` and `MeasurePassDelegate.kt:537–559` in the
[D443 note](perf-dx-compose-rule-2026-12-13.md).

| Gate | Workload | Result |
| --- | --- | --- |
| Built-in instructions | `GUI_LAYOUT_THREADS=1`, `layout_bench 5000 cold1 7`, medians of seven interleaved runs using `/usr/bin/time -l`, load 5.41 to 5.23 on 10 CPUs | 7,800,529,875 for the saved D443 baseline, 7,634,008,305 just before K2, 7,646,373,736 after. ×1.001620 for K2, ×0.980238 overall. |
| Built-in misses | `layout_bench 5000 measure` | 140,005 before and after K2, 60,000 leaf measures. D445 had already lowered the total from 145,005. |
| USER-LAYOUT-MEASURE | 10,000 cold first questions, release, one thread, seven-run medians | Plain 3,909,625 checked vs 3,681,798 unchecked (+22.7827 per question). Cold 3,900,565 vs 3,681,723 (+21.8842). Zero allocations in both modes. Passing the proposal by reference and inlining the stamp check fixed the 66.0015-instruction red run. |
| Run and storage | 16 questions of 1,000 vs 100,000 children | 7,959 vs 7,959 instructions. Test NodeCache 368 → 376 bytes, +8. |

### Verification

* The release generator with `TYPED_SEEDS=300 TYPED_ALL=1 IMA_REPORT=1` and `TYPED_SHARD=i/4`
  for i from 0 through 3 ran 674 seeds × 25 states × four schedules in each mode. All 67,400 observations
  per mode had zero second layouts, zero repeats and zero unequal merges.
* Filtered `typed_layout` keys, baseline, depth controls and mutations passed plain and cold, as did the
  Chrome filters and all 6,688 Taffy fixtures. The cyclic grid rerun passed all 66 filtered typed tests,
  all nine Chrome filters and the grid edit oracle in both modes. It reproduced every count from the 2,790
  depth controls and all seven gated failures in each mode. To reproduce the two failing R5 drivers use
  `SHADCN_RS_AGENT=IMA-EDGE IMA_REPORT=1 RUST_MIN_STACK=33554432 cargo test --locked --release -p gui --features testing --test typed_layout -- depth::ordered_pairs depth::seeded_blocks --nocapture`
  and repeat with `GUI_COLD_CHECK=1`. Add `IMA_EDGES='*'` for growing edges.
* `SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` with all 42 paths below passed again after the cyclic grid
  fix, including gui Clippy on all targets with warnings denied. The scoreboard warns about 42 open architectural or systemic issues, previously 20.

### Candidate merge paths for r1

The earlier append-only measurement rows stay together in `docs/m10/measures.tsv`. No merge requested.

* `crates/gui/src/layout/engine/block.rs`
* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/cache/user.rs`
* `crates/gui/src/layout/engine/flex.rs`
* `crates/gui/src/layout/engine/grid.rs`
* `crates/gui/src/layout/engine/inline.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/leaf.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/position_tests.rs`
* `crates/gui/src/layout/engine/reads.rs`
* `crates/gui/src/layout/engine/row.rs`
* `crates/gui/src/layout/engine/stack.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/src/layout/engine/typed.rs`
* `crates/gui/src/layout/engine/typed/tests.rs`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.html`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.html`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.chrome`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.html`
* `crates/gui/tests/flex_wrap.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `crates/gui/tests/typed_layout/ima.rs`
* `crates/gui/tests/typed_layout/keys.rs`
* `docs/adr/0052-layout-is-one-public-protocol.md`
* `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
* `docs/failure-classes.md`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-d445.tsv`
* `docs/m10/ima-edge-d446.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`
* `tools/measures.txt`

contract-tests: gui::lib::cache::user::tests::*, USER-LAYOUT-MEASURE, typed_layout::{depth::ordered_pairs,depth::seeded_blocks,depth::block_resolution,depth::percentage_height_needs_no_eager_baseline,depth::seed_41_keeps_the_leaf_boundary_outside_the_gate,depth::seed_68_one_step_is_not_accumulation,depth::alignment_requires_baseline_demand,depth::grid_baseline_only_asks_contributors,depth::grid_baseline_percentage_depends_on_the_row,depth::forwarding_height_requires_a_reader,depth::seed_1000149_replays_every_requested_field,depth::batch_and_sequential_placement_agree_on_grid_boundary,depth::fr_wrap_css_under_seed_zero,depth::row_column_wrap_matches_chrome,depth::catches_branching_height,depth::catches_branching_width,depth::catches_extra_per_block,depth::catches_extra_per_same_kind_ancestor,keys::*,baseline_after_stretch_uses_the_resolved_line_height,issue_1084_baseline_rows_lay_each_node_out_once,a_boundary_whose_baseline_moves_moves_what_aligns_on_it,ima_trace_seeded_model_report,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, chrome_layout::{layout_matches_chrome,one_pass_fixtures_match_chrome,class58_ratio_cases}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::{wrapping_flex_lays_out_as_taffy_after_every_change,wrapping_flex_replays_limit_reads}, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change

## r1 after D447 — stopped at the in-domain split

**Architect batch [#1148](../../.kanban/tasks/T-284-issues-assigned-to-architect.md) on #1147.** D447 §15.8
requires a stop here. All observed lengths are finite and within ±33,554,432 px, yet 15 pinned cases fail
the unchanged D446 rule. The table of [D447 results](ima-edge-d447.tsv) includes every single rise,
the two request profiles and example calls for each of the 31 failing transitions, and Chrome box indices.
The 400 px rows remain diagnostic. No merge or review requested.

### Red and green controls

* Before the cap, `depth::lengths_stay_in_the_layout_extent` failed all 32 combinations in each mode.
  For example, the 160-level ColumnWrap/FrGrid MaxContent trace on the sequential schedule contained
  23,366 non-finite observations and 30,550 finite observations outside the extent. Observations include
  both projected and source fields. The largest finite magnitude was 1.5328324e38. The reverse order
  had 23,244 non-finite observations. Seeds 8 and 1000045 reached 8.080623e11 and 1.6282152e21.
* `cache::tests::extent_is_one_key_and_one_answer` first returned 6.030343e25 and 6.0303426e25 separately.
  Now both receive 33,554,432 from one run and one slot. The footprint regression checks the pre-edit
  sizes in bytes, Key 24, (Identity, Probe) 132, Answer 152 and NodeCache 376. Both unit tests pass
  plain and cold.
* The 10-repeat test, the two missing-boundary controls and all four previous growth mutations passed
  in both modes. Saturated answers alone can keep the 160-level chain from issuing an oversized proposal.
  The question mutation initially escaped on this chain. The extent test therefore also sends the original
  two large proposals through the real cache. Skipping input saturation now fails that check. Skipping
  output saturation fails the independent tree check. The rule for R5 is unchanged.
* The comparison follows Blink's large positive and negative offsets in
  `core/layout/grid/grid_layout_algorithm_test.cc:308–325` and endpoint check in
  `core/layout/geometry/box_strut_test.cc:105–123`, and Taffy's explicit 20,000,000 px control in
  `tests/xml/flex/balance_row_large_sizes__border_box_rtl.xml:4–6`. The referee owns its literal E.

### D446 results after the cap

The two release drivers completed 256 pairs and 674 patterns at MaxContent, zero and 400 on all four
schedules, plain and cold. Each mode emitted 2,790 distinct case/limit records. All totals agreed between
schedules and modes. Among the 1,860 pinned combinations, 1,819 had no rise, 26 had one, 14 had two and
one had three. The 15 failures replace the previous seven. Seed 8 now rises once, seed 1000045 is flat
at 231, and seed 1000121 is flat at 126. Every placed box and observed input, output, pair and baseline
passed the extent check.

| Case | Blocks 2–6 at MaxContent | Blocks 2–6 at zero | First edge with more requests at MaxContent |
| --- | --- | --- | --- |
| ColumnWrap/FrGrid | 1120 1120 1120 1147 1187 | same | ColumnWrap → FrGrid, 75 vs 91 |
| FrGrid/ColumnWrap | 1120 1120 1120 1153 1175 | same | ColumnWrap → FrGrid, 74 vs 90 |
| 269 | 841 1039 1079 837 757 | same | FrGrid → RowWrap, 32 vs 48 |
| 276 | 242 290 290 292 266 | 242 290 290 299 270 | FlowRoot → FrGrid, 32 vs 48 |
| 298 | 1536 3155 6600 364 364 | passes | Ratio → FlexRow, 32 vs 48 |
| 1000056 | 405 505 603 710 674 | 712 841 932 803 674 | Percent → FlexColumn, 35 vs 51 |
| 1000140 | 640 813 932 905 761 | same | FrGrid → FrGrid, 32 vs 48 |
| 2000013 | 1090 1199 1254 1254 878 | 1090 1387 1442 1254 878 | Baseline → ColumnWrap, 32 vs 48 |

**Why this needs the architect.** The saturation point and the fractional track assignment create
distinct values well below E. The column probes at `intrinsic.rs:714–716` use the widest contribution
and inset. The fractional track path uses the available width (`grid.rs:810`, `size_tracks`, Taffy
`track_sizing.rs:1347`). The projection keeps the exact inline size. At level 75 in the alternating chain
there are 11 distinct measured widths. At 91 there are 12. A grid dividing 1704.7417 by three sends
568.24725, alongside a 588 px grid leaving 560 for its first track. The former is E divided by three
ten times, rounded in f32. At 75 the 784 px floor had already swallowed this smaller share.
The V answers at 91 both have height 380 but preserve distinct widths. There are also genuinely different
heights below E. Seed 298 level 64 sends 5018.222 and 5018.3335 from ratio parents at 5024.222 and
5024.3335. The heights are 2498.125 and 2498.1563. Neither merging widths nor changing R5 is authorized.

Reproduce using the D446 command above with `IMA_EDGES=failed` to print all failing edges. Use
`IMA_EDGES=d446` for the Chrome controls, including the boolean for each preorder path.

### Chrome and D448

Chromium 145.0.7632.109 ran `depth_chrome.html?case=d446&width=` with max, 0 and 400. Of 1,708
differing boxes, the TSV labels 1,704 **path reached 2^25** using the node's and its ancestors' observed
proposals, answers and boxes. The other four are filed as a correctness bug in #1148. Seed 1000045,
at both zero and 400, has no E on the inspected path for root 0 or side word 256. The golden root is
[0,0,2348,1249] vs gui [0,0,2348,5592530.5]. The golden side word is [0,1229,2348,20] vs gui
[0,5592510.5,2348,20]. The TSV retains the expected and actual values. The root's descendant probes
may still explain the difference, which needs a decision about attribution.

The first release cap build measured 140,005 misses, 60,000 leaf measures and zero saturated fields
on both schedules. With one worker and load 5.46 to 5.61 on 10 CPUs, seven interleaved
`/usr/bin/time -l layout_bench 5000 cold1 7` runs gave medians 7,646,416,425 immediately before the cap
and 7,877,819,095 after, **×1.030263**, above ×1.003. This was before completing projection and margin
coverage. The later stop prevents a final budget verdict. The saved local comparator is
`layout_bench-ima-d447-before`. The pre-IMA-KEYS binary was unavailable. Its historical median
7,273,139,587 in the keys handoff already differs from the current pre-cap binary by more than 0.5%.
The earlier ×1.001620 compared K2 with its immediate predecessor. It cannot establish the cumulative
D448 result.

### Stopping point and remaining work

`extent.rs` owns the boundary test and cold repair. The per-worker u32 is summed with stats and reported
on the final root event. Placement, intrinsic and regular request paths use the numeric boundary.
The user-layout NaN fault path, D448 cost work, final allocation and pool measurements, and the post-cap
674-seed edit replay, Chrome suite, fixtures, oracles and scoped check remain pending at the required
stop. The previous D446 gate results above predate the cap. Both
`cargo clippy -p gui --all-targets --locked -- -D warnings` and
`cargo clippy -p gui --locked --features testing --test typed_layout -- -D warnings` passed under
`SHADCN_RS_AGENT=IMA-EDGE`.

### Candidate merge paths after D447, held for the architect

* `crates/gui/examples/layout_bench.rs`
* `crates/gui/src/layout/engine/block.rs`
* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/cache/user.rs`
* `crates/gui/src/layout/engine/extent.rs`
* `crates/gui/src/layout/engine/flex.rs`
* `crates/gui/src/layout/engine/grid.rs`
* `crates/gui/src/layout/engine/inline.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/leaf.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/position_tests.rs`
* `crates/gui/src/layout/engine/reads.rs`
* `crates/gui/src/layout/engine/row.rs`
* `crates/gui/src/layout/engine/stack.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/src/layout/engine/typed.rs`
* `crates/gui/src/layout/engine/typed/tests.rs`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.html`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.html`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.chrome`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.html`
* `crates/gui/tests/flex_wrap.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `crates/gui/tests/typed_layout/ima.rs`
* `crates/gui/tests/typed_layout/keys.rs`
* `docs/adr/0052-layout-is-one-public-protocol.md`
* `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
* `docs/failure-classes.md`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-d445.tsv`
* `docs/m10/ima-edge-d446.tsv`
* `docs/m10/ima-edge-d447.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`
* `tools/measures.txt`

contract-tests: gui::lib::cache::tests::{extent_is_one_key_and_one_answer,extent_storage_sizes}, typed_layout::depth::{lengths_stay_in_the_layout_extent,extent_referee_catches_each_missing_boundary}, gui::lib::cache::user::tests::*, USER-LAYOUT-MEASURE, typed_layout::{depth::ordered_pairs,depth::seeded_blocks,depth::block_resolution,depth::percentage_height_needs_no_eager_baseline,depth::seed_41_keeps_the_leaf_boundary_outside_the_gate,depth::seed_68_one_step_is_not_accumulation,depth::alignment_requires_baseline_demand,depth::grid_baseline_only_asks_contributors,depth::grid_baseline_percentage_depends_on_the_row,depth::forwarding_height_requires_a_reader,depth::seed_1000149_replays_every_requested_field,depth::batch_and_sequential_placement_agree_on_grid_boundary,depth::fr_wrap_css_under_seed_zero,depth::row_column_wrap_matches_chrome,depth::catches_branching_height,depth::catches_branching_width,depth::catches_extra_per_block,depth::catches_extra_per_same_kind_ancestor,keys::*,baseline_after_stretch_uses_the_resolved_line_height,issue_1084_baseline_rows_lay_each_node_out_once,a_boundary_whose_baseline_moves_moves_what_aligns_on_it,ima_trace_seeded_model_report,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, chrome_layout::{layout_matches_chrome,one_pass_fixtures_match_chrome,class58_ratio_cases}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::{wrapping_flex_lays_out_as_taffy_after_every_change,wrapping_flex_replays_limit_reads}, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change

## r1 after D449

Review IMA-EDGE-A on `1014786f`. This section supersedes the D447 candidate paths and gates above.
D449 removes the boundary clamp, `extent.rs`, the release counter, the saturation variants and
the extent-only tests. The D443 stamp footprint test remains. #1152 is fixed by removing
`Stats::saturated`. Regenerating the comparison with `python3 tools/public_api.py` passed against
the checked-in snapshots, so no snapshot file changed. Accepting the three drift rows would have
published a counter that no longer exists.

The D446 work remains in this patch. A forwarded height enters the recorded reads only at a
consumer. Baseline demand follows contributors, including the grid's cyclic percentage exclusion.
The K0 counters remain diagnostic. K3 removed the old per-node model. K2 enforces D443 on the
internal protocol harness. Public dispatch, placement discard and publication are still #1138
in PROTO-CORE. The Chrome fixtures, earlier red cases and peer citations are in the D446 section.

### R5 and the independent checks

The [domain pins](ima-edge-d449.tsv) come from the uncapped tree. Both modes reproduced every
eight-block vector from the original D446 sweep. The referee walks raw, caller, projected and
source proposals, both intrinsic endpoints, requested answers, margin sets, overflow and all
placement fields. It uses its own literal 33,554,432 and strict inequality on magnitude. It
checks every run against the list. Duplicate, unknown and stale pins fail too.

| Width | In domain | In domain with one rise | In domain with ≥2 rises | Outside | Outside with ≥2 rises |
| --- | ---: | ---: | ---: | ---: | ---: |
| MaxContent | 854 | 7 | 0 | 76 | 4 |
| Zero | 854 | 8 | 0 | 76 | 3 |
| 400 px, diagnostic | 854 | 8 | 0 | 76 | 3 |

All 256 ordered pairs and 674 patterns ran at each width on four schedules plain and cold.
D446 still compares blocks 2–6 of eight 16-level repetitions and rejects two or more strict
increases. The two growth widths have 1,708 in-domain combinations and 152 outside. Including
400 px gives 228 outside, 29 ordered pairs and 47 seeds at each width. Every outside case
passed the single-layout, no-repeat and retention checks. R3 compares every raw request,
including hits, with a separate tree sharing only bit-identical child questions. Each schedule's
complete placement bits, including the root, matched an uncached sequential rebuild. All
schedules agreed on block totals. FrGrid/FrGrid already emits non-finite values at depth 128
at all three widths. The pins preserve that evidence for IMA-EXTENT.

* Replacing the seed 3 MaxContent pin with Typed(Row)/Typed(Row) failed both drivers. The
  former reached 7,500,890,000 px and the latter peaked at 3,612 px. Restoring the TSV passed.
  The cancelling +E and −E margin test first escaped the walk. Collapsing each private component
  with the corresponding signed boundary now detects it even when the sum is zero.
* Seed 41, level 70 at MaxContent, failed R3 on all schedules. The same flex input returned
  33,657,820 px without baseline demand and 33,657,824 px with it. Cold replay always asked for
  lines. Passing the original demand to the unprojected algorithm made both replays exact.
  The two observer controls now also check raw trace events in release. Their original D397
  counter assertions run in debug, where those counters exist. Both profiles passed in both modes.
* All four stationary mutations stayed in domain and were detected at both growth widths on
  every schedule. At sequential MaxContent, blocks 2–6 were 64/80/96/112/128 for one extra per
  block, 336/464/592/720/848 for one per same-kind ancestor, 81/98/115/132/149 for h/h+1 and
  140/264/512/1008/2000 for 2w/2w+1. The eviction mutation also failed the new slot-count
  check after just two distinct probes, without a third request to reveal the missing entry.

### Gates and measurements before the #1153 fix

* With `SHADCN_RS_AGENT=IMA-EDGE`, the filtered release drivers used `--features testing`,
  `RUST_MIN_STACK=33554432` and `IMA_REPORT=1`. Run `depth::ordered_pairs` and
  `depth::seeded_blocks` with `--nocapture` for the domain report. The filtered edit generator
  used `TYPED_ALL=1 TYPED_SEEDS=300` and all four `TYPED_SHARD=i/4` shards. The 674 × 25 × 4
  state checks per mode had zero repeats, second layouts and unequal merges. All 80 selected
  typed checks passed per mode, including 22 `keys::` checks.
* Nine Chrome checks passed per mode, including the ratio matrix and the existing deliberate
  text difference. All 6,688 Taffy fixtures matched bit for bit. The five standard debug edit
  oracles and the extra release flex-wrap replay passed plain and cold. The extended release
  flex-wrap comparison remains separately tracked under #1146 as described above.
* `layout_bench 5000 measure` gave 140,005 misses and 60,000 leaf measures sequentially and in
  parallel on both the one-thread and seven-thread pools. For `GUI_LAYOUT_THREADS=1`,
  `/usr/bin/time -l layout_bench 5000 cold1 7` gave the following medians over seven interleaved
  runs with alternating order. One-minute load went from 6.54 to 5.90 on 10 CPUs.

| Comparison | Retired instructions | Initial D449 / comparison |
| --- | ---: | ---: |
| Initial D449 | 7,648,546,092 | 1 |
| Saved before D447 | 7,647,074,604 | 1.000192 |
| Saved just before K2 | 7,634,314,311 | 1.001864 |
| Saved D443 control | 7,800,457,652 | 0.980525 |
| Saved before IMA-EDGE | 7,296,439,918 | 1.048257 |
| Historical pre-IMA-KEYS `b622107f` | 7,273,139,587 | 1.051615 |

The K2 comparison met ×1.002. The initial cumulative comparison exceeded ×1.002.
[The perf fix below](#perf) closes #1153 in IMA-EDGE. The pre-KEYS executable was
unavailable for interleaving. Its median comes
from the [IMA-KEYS handoff](ima-keys-handoff.md). All six filtered release admission tests
passed plain and cold, with zero allocations and 21.0012 / 21.0011 extra instructions per
question. The 16-question control cost 7,959 instructions for both 1,000 and 100,000 children.
The test NodeCache remains 376 bytes, eight above its pre-K2 footprint.

`SHADCN_RS_AGENT=IMA-EDGE tools/check.sh` passed on the initial 45 paths, including the
public API, workspace check, formatting and all-target gui Clippy with warnings denied.
The separate testing-feature Clippy check for `typed_layout` passed. The scoreboard warned
about 41 open systemic or architectural issues across the workspace, up from 20.

### perf

**#1153 fixed, D443 unchanged.** I first compared K2 to the tree immediately before K2 and
missed the increase earlier in this task. Against the saved pre-EDGE binary the initial increase
was 352,106,174 retired instructions per seven layouts. After the fix the median is **×0.996160**
of pre-EDGE, below ×1.002. The only engine edit for this fix is in
[`trace.rs`](../../crates/gui/src/layout/engine/trace.rs#L239).

**Attribution.** The example unifies the `testing` feature through
[`gui`'s self dev-dependency](../../crates/gui/Cargo.toml#L109). In this release build
`Trace::begin` installs no observer for a normal pass. K0's caller attribution still replaced
the thread-local pass with `None`, then restored it, for each of 115,005 algorithm entries and
25,000 intrinsic misses. That made 140,006 scope entries including the root, up from one.
The [algorithm](../../crates/gui/src/layout/engine/mod.rs#L2592) and
[pair](../../crates/gui/src/layout/engine/intrinsic.rs#L585) sites both participated.

I used [the arm64 instruction profiler](ima-edge-profile.py) with pyQBDI 0.12.1 on macOS.
Each column below is one `5000 cold1 1` run with `GUI_LAYOUT_THREADS=1`. The tool multiplies
executed basic block counts by their lengths in four-byte instructions and attributes them to
`nm -n` text symbols. These are exclusive executable-image counts. The native gate also covers
system libraries and process startup and uses seven layouts per process. Inlined work belongs to
its enclosing symbol. The four largest increases below total 48,512,019 instructions per layout,
or 339,584,133 over seven. The complete image delta is smaller because some calls disappeared.

| Function or symbol | Pre-EDGE | Initial D449 | Fixed | Change behind the difference |
| --- | ---: | ---: | ---: | --- |
| `trace::enter` | 87 | 20,300,880 | 155 | Caller scope installed on every miss |
| `Scope` drop | 72 | 13,020,558 | 93 | Restore the saved pass on return |
| `Trace::start` | 0 | 10,005,435 | 7,935,345 | New K0 run and caller tracking |
| `Trace::sync` | 27,146,098 | 32,331,403 | 24,071,044 | Extra thread-local lookup from `start` |
| `run_own`, main symbol | 24,941,078 | 28,026,232 | 28,141,237 | Caller guard and baseline demand at dispatch |
| `gui_tls::slot_of`, main symbol | 4,825,252 | 7,225,352 | 5,250,277 | Additional thread-local accesses |
| Trace pass `Any::type_id` | 1,780,080 | 3,800,160 | 2,220,100 | Shared slot type checks |
| `intrinsic::query`, including slow path | 26,230,000 | 27,805,000 | 26,945,000 | Pair caller and observation |
| `Trace::observe` | 7,980,252 | 9,275,315 | 9,275,315 | Larger traced request, 20,000 fewer calls |
| `grid::run` | 31,290,000 | 31,360,000 | 31,360,000 | Baseline demand branch, still 10,000 calls |
| `grid::place` | 10,145,000 | 10,295,000 | 10,295,000 | Dry vs final placement, still 25,000 calls |
| `In::resolve` | 12,915,779 | 11,890,779 | 11,890,779 | Fewer size resolutions |
| `child_layout` → `child_request` | 55,277,188 | 53,207,180 | 53,207,180 | Fewer requests under demand-driven baselines |
| `row::preliminary` | 79,525,000 | 77,025,000 | 77,025,000 | 65,000 → 60,000 calls |
| `row::compute` | 35,215,192 | 32,670,190 | 32,670,190 | 65,005 → 60,005 calls |
| `row::generate` | 39,700,006 | 36,650,006 | 36,650,006 | 65,000 → 60,000 calls |
| All executable symbols | 916,932,311 | 958,640,194 | 910,828,358 | −47,811,836 from the fix |

**Fix and control.** `Trace::start` and `Trace::pair` return immediately when `current()` is
empty. An active run synchronizes from the pass it just read. The caller is still restored on
scope exit. The fixed profile shows one scope entry and one drop. This isolates the improvement
without touching read masks, LIMIT forwarding, baseline demand, grid sizing, K2 admission or the
R5 gate. No cost was reassigned to another budget.

For the native gate I alternated order over seven interleaved pairs of
`GUI_LAYOUT_THREADS=1 /usr/bin/time -l "$binary" 5000 cold1 7` on 10 CPUs. One-minute load went
from 5.96 to 5.88. The saved pre-EDGE median was 7,296,464,918. The trace fix brought the initial
7,648,546,092 down to **7,268,447,710**, saving 380,098,382. The fixed result is also ×0.999355
of the historical pre-KEYS median. Both one-thread and seven-thread `5000 measure` runs returned
140,005 misses and 60,000 leaf measures on the sequential and parallel schedules.

To reproduce the per-symbol profile for either binary, set `binary` to the relevant executable.
The pre-EDGE executable is `layout_bench-ima-edge-before` in the agent's release examples directory.

```sh
export SHADCN_RS_AGENT=IMA-EDGE
binary="$(tools/bin/target-dir)/release/examples/layout_bench"
uv run --no-project --with pyqbdi==0.12.1 --python 3.12 python docs/m10/ima-edge-profile.py "$binary"
```

**Verification.** The steady-pass regression originally read the debug-only layout count in
release and got zero even on the first pass. It now compares traced and idle work and geometry,
checks a single layout event, child attribution and an empty steady pass, and retains the
debug counter check. All 26 focused trace, pair, worker, edge and mutation tests passed plain
and cold in debug and release. Both release R5 sweeps reproduced all 2,790 block vectors and
the exact domain pins. The profiler is the only new merge path.
The testing-feature Clippy check and scoped `SHADCN_RS_AGENT=IMA-EDGE tools/check.sh`
passed on the final 46 paths, including all-target gui Clippy and the API snapshots.
The existing scoreboard warning remained at 41 open systemic or architectural issues.

### Issue disposition

* #1127 and #1133 are legal CSS pass-down under D442/D449. The K0 named-seed table and
  `edge_flex_auto_basis_and_definite_height` give the source and Chrome control. Seeds
  2000001, 3000000, 45 and 250 each had zero rises at both growth widths. #1137 closes by
  D444. Seed 0 and Typed(Row)/Css(ColumnWrap) also had zero rises at both widths.
* #1139 is the typed Hug translation limit. The pure CSS reduction agrees at 124 px. #1144
  tracks the separate ratio descendant. #1142 is fixed by read propagation. #1143 is the
  isolated rise covered by D446.
* #1145 was superseded by the numeric-domain ruling. D449 resolves the R5 part of #1148.
  IMA-EXTENT owns #1147, class 63, D448 and the four seed 1000045 Chrome boxes under #1149.
  #1152 and #1153 are fixed. No IMA-EDGE issues remain open.

### Merge paths

Keep the 148 existing appends in `docs/m10/measures.tsv` intact. The D447 TSV records the
superseded experiment. Only the D449 TSV supplies domain pins.

* `crates/gui/src/layout/engine/block.rs`
* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/cache/user.rs`
* `crates/gui/src/layout/engine/flex.rs`
* `crates/gui/src/layout/engine/grid.rs`
* `crates/gui/src/layout/engine/inline.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/leaf.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/position_tests.rs`
* `crates/gui/src/layout/engine/reads.rs`
* `crates/gui/src/layout/engine/row.rs`
* `crates/gui/src/layout/engine/stack.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/src/layout/engine/typed.rs`
* `crates/gui/src/layout/engine/typed/tests.rs`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.html`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.html`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.chrome`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.html`
* `crates/gui/tests/flex_wrap.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/baseline_edits.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `crates/gui/tests/typed_layout/ima.rs`
* `crates/gui/tests/typed_layout/keys.rs`
* `docs/adr/0052-layout-is-one-public-protocol.md`
* `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
* `docs/failure-classes.md`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-d445.tsv`
* `docs/m10/ima-edge-d446.tsv`
* `docs/m10/ima-edge-d447.tsv`
* `docs/m10/ima-edge-d449.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-profile.py`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`
* `tools/measures.txt`

contract-tests: gui::lib::cache::user::tests::*, USER-LAYOUT-MEASURE, typed_layout::{depth::ordered_pairs,depth::seeded_blocks,depth::block_resolution,depth::domain_pins_are_unique_and_reachable,depth::domain_boundary_is_strict_even_for_cancelling_margins,depth::catches_eviction_without_a_reask,depth::percentage_height_needs_no_eager_baseline,depth::seed_41_keeps_the_leaf_boundary_outside_the_gate,depth::seed_68_one_step_is_not_accumulation,depth::alignment_requires_baseline_demand,depth::grid_baseline_only_asks_contributors,depth::grid_baseline_percentage_depends_on_the_row,depth::forwarding_height_requires_a_reader,depth::seed_1000149_replays_every_requested_field,depth::batch_and_sequential_placement_agree_on_grid_boundary,depth::fr_wrap_css_under_seed_zero,depth::row_column_wrap_matches_chrome,depth::catches_branching_height,depth::catches_branching_width,depth::catches_extra_per_block,depth::catches_extra_per_same_kind_ancestor,keys::*,baseline_after_stretch_uses_the_resolved_line_height,issue_1084_baseline_rows_lay_each_node_out_once,a_boundary_whose_baseline_moves_moves_what_aligns_on_it,ima_trace_seeded_model_report,edge_flex_auto_basis_and_definite_height,ima_trace_referee_imports,ima_trace_steady_pass_has_no_questions,ima_trace_observes_worker_questions_and_steady_children,intrinsic_pair_runs_once_across_keywords_and_heights,ima_trace_review_observer_modes,ima_trace_review_distinct_available_widths,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, chrome_layout::{layout_matches_chrome,one_pass_fixtures_match_chrome,class58_ratio_cases,class58_ratio_matrix,class58_covering_array}, taffy_fixtures::taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, flex_rows::flex_rows_lay_out_as_taffy_after_every_change, flex_columns::flex_columns_lay_out_as_taffy_after_every_change, flex_wrap::{wrapping_flex_lays_out_as_taffy_after_every_change,wrapping_flex_replays_limit_reads}, grid_rows::grid_rows_lay_out_as_taffy_after_every_change, block::block_flow_lays_out_as_taffy_after_every_change

## r2

r2 follows [the r2 brief](ima-edge-r2-brief.md) under D454 and ADR-0055 §3 ("A forwarded limit is a typed
token"). It fixes the four r1 findings: Claude F1, and Codex IMPORTANT 1, 2 and 3. The Codex engineer hit a usage
limit mid-round. I took over from the tree, checked the code against the brief, and ran every gate.

### Change

* **`Fwd` ([`reads.rs`](../../crates/gui/src/layout/engine/reads.rs)).**
  * `In::forward_height()` returns `Fwd`, which has no getter, `Deref`, `PartialEq` or `Into`. Only
    `minus`, `clamp_by` and `or_keyword` transform it, and the result stays a `Fwd`.
  * `Fwd::local` marks a replacement that does not depend on the parent's limit: a known height, a keyword
    substitution, or a divided line.
  * `fwd.value(parent_in)` is the only way to get a number, and it records the parent's `LIMIT`.
  * `ChildQ::forwarding` is the only way to put a forward into a question.
  * `View::child_layout` is the only function that answers a `ChildQ`. When the question carried a forward, it
    ORs `LIMIT` from the answer it used into the running parent's reads. For a run that answer is the run's
    own mask; for a hit it is the hit entry's stored `Reads` (`answer_child` sets `selected`). It never uses
    `last_reads`.
  * `child_output` wraps `child_layout`. This covers the basis, minimum and cross probes on hits as well.
    `batch_probes` only warms the cache, and `intrinsic_min` asserts that it receives no forward.
* **Deleted.** `forwarded_height`, `consume_limit`, and every `last_reads.has(LIMIT)` decision. A grep of
  `crates/gui/src/layout/engine` finds none of them.
* **`value()` sites.**
  * The stretch and known-height substitution in `determine_flex_base_size` and in the content contribution
    (`flex.rs` around lines 1018-1036 and 1662-1680).
  * `cross_limit`, `item_limit` when it divides lines or substitutes the parent, and a column's main space.
  * Row `known.height` / `ckd.height` (`row.rs:659`, `782`).
* **Keyword substitution.** The cross probe's substitution is `Fwd::local` (`flex.rs:1881`). The earlier
  basis and minimum probes have already propagated their reads through `child_layout`.
* **Other containers.** Grid, stack and inline still read the available height directly through
  `available_height()`. That over-records rather than under-records, which matches D446's rule for
  containers that use the value.
* **Grid auto-repeat (Codex 3; [`grid.rs`](../../crates/gui/src/layout/engine/grid.rs) `row_repetitions`
  and `Dry::first_dependent_row`).**
  * The repeat count is resolved from the template, not from the explicit row count, which includes rows that
    the areas add. This follows Taffy's `explicit_grid.rs:305-309`.
  * Area-only rows continue the auto-row cycle, as in Taffy's `explicit_grid.rs:354-362`.
  * The throwaway recorder in `row_repetitions` is sound because its only caller, `Dry::line`, runs under
    `grid_answer(view, inputs.taffy())`, which already records every bit.

### Red tests, variants and generator

The r1 tree no longer exists, so the original repros cannot be shown red against it. The five broken variants
are the red evidence: each one turns its repro red on all four schedules.

* **Repros**, in [`typed_layout/forwarding.rs`](../../crates/gui/tests/typed_layout/forwarding.rs). Each runs
  on four schedules, fresh and warm, with the heights in both orders.
  * `edge_typed_wrap` (Claude F1): row-wrap > typed row > column-wrap, heights 40/80, answers 20×80 / 10×80.
  * `edge_stretch`, `edge_stretch_layout` and `edge_content` (Codex 1): heights 16/68 give 20/34. The layout
    gives the column 28×20 / 68×34, with the sibling at x 28 / 68.
  * `edge_keyword` (Codex 2): widths 16/68. The warm run asserts that both horizontal probes are hits.
  * `unused_forward`: an unread forward leaves one entry, and the second question is a hit.
  * `edge_grid_area` (Codex 3): asserts the contributor index, that the measure equals the placement, and the
    first baseline. It covers five configurations: no areas, areas, areas with fixed auto rows, and a 20 px
    track with gap 0 and with gap 1.
* **Broken variants** (`broken_forwards`). Each must produce one merge:
  * `SkipPropagation`;
  * `SkipForwardValue`, where `value()` records nothing;
  * `LastRunOnHit`, which inherits the node's previous run instead of the hit entry's mask, on the warm hit path;
  * `DropKeywordForward`.

  The unused-forward control also checks `ForwardIsRead`: two entries and one split.
* **Generator.** `depth::forwarding_height_edits` runs `forwarding::generated` over `generator_seeds(300)`.
  That covers 674 seeds, the stretch, content, typed and keyword shapes, and four schedules. Each seed draws
  heights, order, layout and warm state, and requires zero merges, zero repeats and identical answers on every
  schedule. The stretch shape is a multi-line row.

### Gates

All runs use `SHADCN_RS_AGENT=IMA-EDGE RUST_MIN_STACK=33554432`, plain and with `GUI_COLD_CHECK=1`.

* **Focused, debug.** `forwarding::`, `keys::`, `depth::forwarding*`, `depth::grid_baseline*` and
  `depth::alignment_requires*`: 35/35 in each mode.
* **D449 R5, release.** All 30 `depth::` and `forwarding::` tests pass in each mode, including the four
  stationary mutations, the domain pins and the eviction check.
  * The `IMA_REPORT=1` sequential report (`ima-edge-r2-r5.log`, ignored) has all 2,790 block vectors. Each of
    MaxContent, Zero and 400 px has 854 in-domain chains and 76 outside, with **0 in-domain chains rising on
    two or more steps**. This is the same split as r1.
  * Mutation vectors: h/h+1 gives 47,64,81,…,166. 2w/2w+1 gives 31,62,124,… at Zero and 47,78,140,… at
    MaxContent.
* **Edit generator, release.** `TYPED_ALL=1 TYPED_SEEDS=300` over all four `TYPED_SHARD=i/4`: 8/8 pass. That is
  674 seeds × 25 states × 4 schedules with 0 repeats, 0 second layouts and 0 unequal merges.
* **Oracles, debug.** `taffy_fixtures` 2/2, all 6,688 fixtures bit-identical. `chrome_layout` 10 pass and 1
  ignored (the existing deliberate difference). `block` 5/5, `flex_rows` 9/9, `flex_columns` 3/3, `grid_rows`
  8/8, and `flex_wrap` `wrapping_*` plus `oracle_regression_wrapping_edit` 3/3. The release
  `wrapping_flex_replays_limit_reads` passes.
* **`layout_bench`.**
  * `5000 measure` gives 140,005 misses and 60,000 leaf measures, sequential and parallel, on both the one- and
    seven-thread pools.
  * Instructions: seven interleaved pairs, alternating order, `GUI_LAYOUT_THREADS=1 /usr/bin/time -l … 5000
    cold1 7`. The median is 7,289,010,577 against 7,297,005,769 for the saved pre-EDGE binary, **×0.998904**,
    within D443's ×1.002. Load was 5.2-5.3 on 10 CPUs.
* **Checks.** Scoped `tools/check.sh` over the 47 paths below: PASS. It covered public API, workspace check,
  fmt, the D426 and edge scans, and all-target gui Clippy. The existing scoreboard WARN, engine debt 41, is
  unchanged. Testing-feature Clippy on the gui lib, `typed_layout` and `flex_wrap` with `-D warnings` is clean.

### Found while gating (filed, not in r2's scope)

* **What failed.** `flex_wrap` `positioned_edits::positioned_text_after_two_containing_block_widths_matches_cold`
  fails on seed 92 in both modes. The root is 263×267 against Taffy's 287.
* **Not incrementality.** Live equals a fresh build, and forcing `forward_height` to always record leaves the
  failure unchanged.
* **The cause.**
  * The tree reduces to three nodes: a column-wrap root at 48 × MaxContent, holding a column, holding a text
    leaf with width 30%, height max-content and `align-self: stretch`.
  * Taffy 0.15.1 stretches an item whose resolved cross size is `None` (`flexbox.rs:999-1004`). It measures the
    leaf at a known width of 42: 5 lines, so the column is 107 px.
  * Our `stretches()` (`flex.rs:94-98`) also requires the cross style to be `auto`. It measures at the
    min-content width 56: 4 lines, so the column is 87 px.
  * Allowing that stretch fixed seed 92 in an experiment, which I then reverted.
* **Why I did not fix it.** `stretches()` is unchanged since master. r1's gate ran `flex_wrap` filtered to
  `wrapping_*`, so this test was never in IMA-EDGE's gate. The fix changes the flex base-size fidelity rule,
  which is outside D454.
* **Filed** as **#1157**, owner IMA-INTRINSIC, next to #1146.

### Issues

* Resolves the four r1 review findings (Claude F1, Codex IMPORTANT 1-3).
* No IMA-EDGE issue is open. #1127, #1133, #1139, #1152 and #1153 were already fixed.
* Filed #1157 for IMA-INTRINSIC.

### r2 merge paths

Keep the existing appends in `docs/m10/measures.tsv` intact.

* `crates/gui/src/layout/engine/block.rs`
* `crates/gui/src/layout/engine/cache.rs`
* `crates/gui/src/layout/engine/cache/user.rs`
* `crates/gui/src/layout/engine/flex.rs`
* `crates/gui/src/layout/engine/grid.rs`
* `crates/gui/src/layout/engine/inline.rs`
* `crates/gui/src/layout/engine/intrinsic.rs`
* `crates/gui/src/layout/engine/leaf.rs`
* `crates/gui/src/layout/engine/mod.rs`
* `crates/gui/src/layout/engine/position_tests.rs`
* `crates/gui/src/layout/engine/reads.rs`
* `crates/gui/src/layout/engine/row.rs`
* `crates/gui/src/layout/engine/stack.rs`
* `crates/gui/src/layout/engine/trace.rs`
* `crates/gui/src/layout/engine/typed.rs`
* `crates/gui/src/layout/engine/typed/tests.rs`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_grid_demand.html`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.chrome`
* `crates/gui/tests/chrome_layout/engine/baseline_percent.html`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.chrome`
* `crates/gui/tests/chrome_layout/engine/fr_wrap_1139.html`
* `crates/gui/tests/flex_wrap.rs`
* `crates/gui/tests/typed_layout.rs`
* `crates/gui/tests/typed_layout/baseline_edits.rs`
* `crates/gui/tests/typed_layout/depth.rs`
* `crates/gui/tests/typed_layout/depth_chrome.html`
* `crates/gui/tests/typed_layout/depth_pair.chrome`
* `crates/gui/tests/typed_layout/edge.rs`
* `crates/gui/tests/typed_layout/edge_chrome.html`
* `crates/gui/tests/typed_layout/forwarding.rs`
* `crates/gui/tests/typed_layout/ima.rs`
* `crates/gui/tests/typed_layout/keys.rs`
* `docs/adr/0052-layout-is-one-public-protocol.md`
* `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
* `docs/failure-classes.md`
* `docs/m10/ima-edge-blocks.tsv`
* `docs/m10/ima-edge-d445.tsv`
* `docs/m10/ima-edge-d446.tsv`
* `docs/m10/ima-edge-d447.tsv`
* `docs/m10/ima-edge-d449.tsv`
* `docs/m10/ima-edge-handoff.md`
* `docs/m10/ima-edge-k0.tsv`
* `docs/m10/ima-edge-profile.py`
* `docs/m10/ima-edge-r5.tsv`
* `docs/m10/measures.tsv`
* `tools/measures.txt`

These coordination notes are outside the claim. The orchestrator can commit them with the checkpoint:
`docs/m10/ima-edge-r1-brief.md`, `docs/m10/ima-edge-r2-brief.md`, `docs/m10/review-ima-edge-r1-codex.md` and
`docs/m10/review-ima-edge-r1-claude.md`.

contract-tests (r2, in addition to the r1 line above): typed_layout::{forwarding::edge_typed_wrap,forwarding::edge_stretch,forwarding::edge_stretch_layout,forwarding::edge_content,forwarding::edge_keyword,forwarding::unused_forward,forwarding::broken_forwards,forwarding::edge_grid_area,depth::forwarding_height_edits,depth::forwarding_height_requires_a_reader,depth::ordered_pairs,depth::seeded_blocks,depth::catches_*,keys::*,typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit}, taffy_fixtures, chrome_layout, block, flex_rows, flex_columns, grid_rows, flex_wrap::{wrapping_flex_lays_out_as_taffy_after_every_change,wrapping_flex_replays_limit_reads,oracle_regression_wrapping_edit} (plain and cold), USER-LAYOUT-MEASURE / layout_bench 5000 measure 140,005 / 60,000
