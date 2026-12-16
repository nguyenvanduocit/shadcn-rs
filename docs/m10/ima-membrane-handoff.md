# IMA-MEMBRANE handoff (#1147, class 63)

IMA-MEMBRANE is an engine-lane task with a cap of 3. It replaces IMA-EXTENT, which is parked after a loop break.

## Canonical sources

The decisions are canonical, and these two rows are binding:
- **D462** (architect; supersedes D460's coverage, keeps D447's contract and D449's R5-by-domain): the membrane
  design.
- **D463** (performance-dx-lead; supersedes D461): the budget and the measurement method.

Read them in full in `docs/decisions.tsv`.

The contract text is **ADR-0055 §7**, rewritten for D462. Its status is proposed.

Two notes give the reasoning:
- `docs/research-2026-12-13-layout-extent-root.md` is the loop-break note. It covers why per-producer guards never
  close, the peers, and the choke points with file:line.
- `docs/research-2026-12-13-ima-extent.md` is IMA-EXTENT's earlier note.

## Why this task exists

IMA-EXTENT r1 put the bound on the producers of each value. That approach followed D449, then D460.

Both r1 reviews failed it in class 63:
- `docs/m10/review-ima-extent-r1-claude.md`: child questions computed as `inner − negative margins` reach 1.8e38, ∞
  and NaN in release. Own-grid `Track::Px` skips the entry clamp.
- `docs/m10/review-ima-extent-r1-codex-sub.md`: these producers are unguarded too: auto margins, `line_cross` plus
  margins, the overlay `Edge::Span`, and the typed `Lay` inputs (`Slot::Fixed`, `Item::min`/`max`, `Offset`).

In every case debug panics while release publishes the value.

Producers are an open set. The channels between nodes are a closed set: the question, the answer and the placement.
So D462 bounds the channels instead of the producers.

## Starting point

The uncommitted IMA-EXTENT work in the tree is the base:
- `crates/gui/src/layout/engine/**`, including the new `domain.rs`;
- `crates/gui/tests/typed_layout/depth.rs` and `crates/gui/tests/chrome_layout.rs`;
- `docs/api/gui.txt` (`Stats::saturated`);
- `docs/failure-classes.md` (class 63);
- ADR-0055.

Keep from it:
- the entry clamps;
- `domain::measured`;
- the fixed-point Sum, Percent and Ratio sites;
- the `Lengths` referee;
- the Chrome controls;
- the R5 gate and the D449 pins.

Delete what D462 (5) lists:
- the producer and placement guards;
- `placed`, `entered_placement`, `sized`, `overflowed`, `enter_question` and `enter_output`;
- R4's per-arm logic;
- the debug-only crossing asserts `check_question`, `check_output` and `check_placement`.

## What to build (D462)

### 1. `domain::admit`

One function, the same in every build:
- `|x| ≤ E` is returned unchanged.
- `±∞` and `|x| > E` become `±E`.
- NaN becomes 0.

It is counted on the cold path (`Stats::saturated`), with one integer-max reduction per struct.

### 2. Three newtypes with private constructors in `domain.rs`

Each newtype makes a site that skips admission fail to compile.

**`Asked`** (questions):
- Admitted after projection.
- Taken by `In::new` and by `NodeCache::store_for`.
- `Node::cached` re-probes with the admitted question only when the raw question is out of domain (cold path).
- `compute_against`, the floats path and `leaf_width` adopt the lookup, admit, re-probe, run, store sequence.
- The intrinsic pair admits in `BoxWidths::resolve`.

**`Sealed`** (answers):
- Covers every answer field, sealed once at the end of `run_own`, at `leaf_width`'s store, and at the pair's outer
  sum.
- `store_for` takes `Sealed`.

**`Published`** (placements):
- `Node.layout`, written only through `set` and `set_overflow`.
- Admits every length of a changed placement, fused into the existing moved compare.
- Replaces `write_layout` and the per-algorithm writes listed in D462.

### 3. Fixed-point rule (seed 261)

A container lays its children out in the size it will answer. The own-size sources form a closed list:
- (a) the definite size from the parent;
- (b) the specified style, where a percentage over 1 is a saturating calc;
- (c) ratio transfer;
- (d) the content Sum sites, with row, stack, the own grid and inline brought onto a Sum site;
- (e) min and max.

### 4. Entry clamps, off the layout path

- `BoxStyle::settled`, including grid `Track::Px` and the writes after settled (`patch.rs:1247-1252`,
  `layers.rs:328-330`).
- Bounded scalars: percent, aspect ratio, grow, shrink and fr.
- `Lay` takes a bounded `Px` for `Slot::Fixed`, `Item::min`/`max` and `Offset::px`, and a bounded `Fraction` for
  `Offset::fraction`.
- Leaf measures stay on `domain::measured`.

### 5. Referee (D462 (6), closes class 28 for this area)

- **R-a.** Draw hostile magnitudes for every numeric input field: {0, -0, 1e-45, 1, E-1, E, E+1, 2E, 3E, 1e30,
  f32::MAX, ±inf, NaN} × sign.
  - Margins are also negative, auto and percent (-100%, 300%).
  - Place them at depth 1–4 under every container kind, and splice them into the depth chains.
  - Assert, in both release and debug:
    - every question, answer and published field is finite and within the referee's own literal E;
    - debug output equals release output bitwise;
    - cold equals live;
    - schedule invariance;
    - one layout per node.
- **R-b.** A membrane-only build passes R-a, and each membrane piece made identity turns R-a or R-d red. This
  replaces `set_unguarded_site`'s producer variants.
- **R-c.** The generator destructures every input type exhaustively, with no `..`, so a new field fails to compile
  until the generator draws it.
- **R-d.** Fixed point: a cold layout of each node's subtree at known = its published size reproduces its children's
  placements bitwise.
  - Broken variants: skip a Sum site, skip the ratio site, keep a percentage over 1 plain.

## Budget (D463)

- At most **×1.008** against the same tree with `admit` as identity; the target is ×1.006.
- At most **×1.013** against pre-IMA-KEYS. This ceiling stays hard until RELEASE.
- Counts stay exact: 140,005 misses, 60,000 leaf measures, 0 saturated, no new allocation.
- The creep attribution owed under D461 is still owed. The guards-off tree is at about ×1.0043; split it before and
  after IMA-EDGE.

**Published levers (required):**
- Fold the check into `set()`'s 22-field compare as one pass and one branch.
- Skip a placement equal to the stored one (NaN still forces the check).
- Write the reduction so LLVM emits vector max instructions, in safe code.

**Method:**
- One tree, two arms that differ by a single RUSTFLAGS cfg.
- Gate on the `dist` profile (one codegen unit) and also record `release`.
- Rebuild the pre-IMA-KEYS base the same way.
- Run 7 interleaved runs per arm on a quiet machine. Report medians, spread and text sizes.
- The noise band is ±0.3%, or the run spread if that is larger.
- A ratio below 1 − band, or a difference not attributable to admit, seal and publish, blocks acceptance until it
  is explained.

## Gates (own tests only, plain and cold)

- `depth::` (the R-a to R-d referees, the extent test, R5, the D449 pins)
- the four typed-generator shards
- `keys::`, `forwarding::`
- `taffy_fixtures` (bit-identical)
- `chrome_layout`
- `flex_rows`, `flex_columns`, `flex_wrap`, `grid_rows`, `block`
- `layout_bench` counts
- `USER-LAYOUT-MEASURE`
- `score.py --measure`, through the in-memory sink; never write `measures.tsv`
- `tools/check.sh` on the claimed paths

Known pre-existing failures, which are not this task's:
- #1146 (flex_wrap, release overflow)
- #1166 (flex_rows, release overflow)
- #1163 and #1164 (fr grid vs Chrome)

## Claims

- `crates/gui/src/layout/engine`
- `crates/gui/src/layout/boxstyle.rs`, `crates/gui/src/layout/lay.rs`, and the `patch.rs` and `layers.rs` sites
  (claim those files when you need them)
- `crates/gui/tests/typed_layout`, `crates/gui/tests/typed_layout.rs`
- `crates/gui/tests/chrome_layout*`
- `docs/m10/ima-edge-d449.tsv`
- `docs/api/gui.txt`
- `docs/failure-classes.md`
- ADR-0055
- this handoff

Do not touch `crates/gui/src/list` or `sum_tree.rs`; LIST-EXTENT-CAP owns them.

## Report

Append an "r1" section to this handoff with the merge paths and a contract-tests line.
