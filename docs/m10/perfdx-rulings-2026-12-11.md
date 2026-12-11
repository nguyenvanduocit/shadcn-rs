# Performance-dx-lead rulings for the issue burn, 2026-12-11

These rulings answer the performance-dx-lead items in `docs/m10/issue-burn-2026-12-11.md` §2 and the L2-COUNTS
budget. The canonical text of each ruling is its row in `docs/decisions.tsv`. Handoffs and review briefs must cite
the Dnnn.

| Issue | Decision | Outcome |
|---|---|---|
| 473, 474, 475, 798 | D366 | D354 co-signed with five amendments. The three API tasks carry them |
| 797 | D367 | D355 co-signed. The lint reason states the fix, and the ban covers trait-method paths |
| 253 | D368 | D356 co-signed. A View can never be shown against the wrong Snapshot, and TABLE-VIEW-MEASURE proves the work is length-independent |
| 737 | D369 | Per batch, plus a compound ceiling of +5.0% per case. The issue is closed |
| 695 | D370 | Measurement defined. It runs in BENCH-QUIET |
| 898 | D371 | Quantum is 125 ns, applied in the frames blob only. Task FIELD-PRECISION (S) runs after the tier-3 telemetry tasks |
| 92 | D372 | Budget set for L2-COUNTS |

## What each task must carry

**API-TEXT-LAY, API-BIND-FORWARD, API-PARTS (D354 + D366).** These rules come on top of D354.
- `x(args, |cx| parts)` is a small generic shim. It collects the parts once and calls a non-generic body. The
  mono-stats ratchet must not rise.
- The positional value parameter is a gui-owned trait (working name `IntoBind<T>`). It is implemented directly for
  `Bind`, `Model` and `Signal`. Its `#[diagnostic::on_unimplemented]` message names both forms: a `Model` or
  `Signal` for a controlled value, and `Bind::default_value(v)` for an uncontrolled one. A plain value is never a
  `Bind`.
- A forwarded setter costs the same as the direct `Div` call: 0 extra allocations, and the `Div` is never taken
  and replaced. A test compares a `Button` built with 5 forwarded setters against the same `Div` chain.
- A fixed `text` makes 0 bindings. A bound re-run allocates no more than `text_bound` does today.
- In every one of these tasks, no `score.py --measure` line may rise in setups, unmounts or bindings.

**TOKEN-NO-STYLE-CHECK (D355 + D367).** The poc must fail clippy in three forms: a method call, UFCS, and a call
through a generic `S: Styled`. The reason string must say where the styling goes.

**TABLE-VIEW (D356 + D368).** Two requirements.
- A mismatch test: new data arrives while the old view is still shown. The architect picks the shape in the
  handoff: either one value carries the View and its Snapshot, or a mismatch is a named fault.
- A `TABLE-VIEW-MEASURE` line goes in `tools/measures.txt`, with three cases: a view delivered after a sort, one
  delivered after a filter, and a steady frame. Each case reports `ui_compares` = 0. Setups, unmounts, bindings
  and allocations must be equal at 10,000 and 1,000,000 rows.

**GUI-MONO-DEBT (D369).** Any batch that touches a hot path appends its same-tree MONO_COST pair to a chained
ledger in `docs/m10/measure-gui-mono.md`. Each delta is the mean of two after runs over the mean of two before
runs. The compound since pre-1a must stay at or below +5.0% per case.

Standing now: read +1.3%, recompute +2.4%, dispatch +3.0%, rebuild +2.9%, rows +2.2%. The dispatch figure is an
upper bound because the 1a-prime pair was not taken on the same tree.

**FIELD-PRECISION (D371).** S size, after TELEMETRY-DATA-LOSS and TELEMETRY-CLASS26.
- Only the frames-blob encoder quantises. It rounds each time column to the nearest 125 ns, on the absolute value,
  before delta coding. The record block, the detectors and the profile fold stay in exact ns.
- Pass: App Data at or below 300,000 B/min, and the field-like App Data case at or below 400,000 B/min, both on the
  FIELD-DELTA measure.
- Fallback: 250 ns is pre-approved if the 400 KB line is missed. Nothing coarser is allowed without a new ruling.

**L2-COUNTS, issue 92 (D372).**
- The shortcut applies only to nodes with `width_reads_height` false. A broken variant (the shortcut on a
  flag-set node) must be caught.
- The seed-250 shape asserts the hit.
- `layout_bench -- 5000`, both schedules: misses at or below a before taken on the same tree.
- `the_bridge_region_scales_by_a_constant_factor`: misses/node must not rise on any shape.
- KEPT stays at or below 20.
- 1-thread cold instructions at or below before x 1.01, measured with `layout_bench -- 5000 cold1 7` as the
  median of 7 interleaved runs on a quiet machine.

## BENCH-QUIET gains issue 695 (D370)

Add 695 to BENCH-QUIET (queue #25). Add `crates/gui/src/list/virtual_list/windowed/tests.rs` to its paths. The
task needs a quiet machine and has no review.

- **Harness.** An `#[ignore]` measurement, `aligned_open_worst_frame`, that reuses `AlignedOpening`.
- **Workload.**
  - Window and list: 800x600 at scale 1. 1,000 rows, a 24 px estimate, `fit_rows(600)`. The trigger is at
    y = 300 and the aligned row is k = 500.
  - Shape W: every other row is 0.5 px.
  - Shape Z: the ShortThenZero pattern.
  - Shape R: all rows 24 px. This is a reference only.
  - The row body has the same nodes as a shadcn SelectItem.
  - 15 fresh scenarios per shape, after 2 warm-ups.
- **Command.** `cargo test -q --release --locked -p gui --lib aligned_open_worst_frame -- --ignored --nocapture --test-threads=1`
- **Output per shape.**
  - `ui_ms`: build + layout + paint of the opening `FrameReport`, as a median and a max.
  - `instr`.
  - `passes`.
  - `setups`.
  - `alloc`.
- **Environment.** The B0 Mac, 10 CPUs, a 1-minute load below 10 at the start and at the end, and nothing else
  building. Record the load and the commit.
- **Budget.**
  - Deterministic: passes at or below 3, no over-alignment fault, setups at or below n.
  - Time: the max `ui_ms` of shapes W and Z is at or below 16 ms.
- **Outcome.**
  - Met: resolve 695 with the numbers.
  - Over 16 ms: the architect revisits D255 before RELEASE.
