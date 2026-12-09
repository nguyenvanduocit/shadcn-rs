# Handoff: GUI-STICKY

This is an engine-lane task with a cap of 3 rounds. It covers issue 300.

## Canonical design

- **ADR-0045** (`docs/adr/0045-sticky-is-a-scroll-constraint-the-compositor-applies.md`), as amended by its section
  "Amended by ADR-0048". That section is D276.
- **D259** gives the performance-dx-lead's conditions, which are the acceptance criteria: STICKY-MEASURE, and the
  chainable `Sticky::top(0.0).left(0.0)`.
- ADR-0045 becomes accepted when STICKY-MEASURE passes.
- Background: ADR-0046 (slots), ADR-0048 (scroll space), and D270(c) (built-bounds clamp of the shown offset).

## Engineer instructions (D276)

1. Store the constraint boxes in the scroller's content space, in a side table keyed by the sticky node's slot and
   indexed by its scroller's slot. A LIST-COORDS rebase rewrites them in the same commit.
2. Evaluate the single pure clamp function in two places:
   - the ADR-0048 commit-apply resolve, after the scroll sum;
   - live fling frames, for the scrolled scroller's sticky entries only.

   Its input is the shown offset (D270(c)), never the target.
3. Round the displacement to whole device pixels, and write it only when it changes.
4. Do not evaluate sticky in UI hit tests. The UI calls the function only in `Frame::to_window` and for AccessKit.
5. AccessKit sends `access_sent == 1 + changed sticky nodes`.
6. Write failure-class tests for classes 3, 9, 11, 26, 31 and 34, plus Chromium's sticky edge tests. Show that two
   broken variants fail: feeding the live frame the target offset, and skipping the rounding.

## Process (engine lane)

1. Use ADR-0045's peer section, adding to it in `docs/research-2026-12-09-sticky.md` if needed.
2. Write the red tests first. Add sticky steps, including nested scrollers and rebases, to the layout generator.
3. Prefix cargo with `SHADCN_RS_AGENT=GUI-STICKY` and run one cargo at a time. Run only filtered tests, plain and with
   `GUI_COLD_CHECK=1`, plus `cargo check --workspace`. Then run `tools/check.sh <paths>`.
4. Do not hard-code `SHADCN_RS_AGENT` in `tools/measures.txt`.
5. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

GUI owns the sticky geometry and its presentation. The API follows D259
and ADR-0045 as amended by D276. Layout publishes the flow box, containing
block and scrollport in the nearest scroller’s content space. Paint keeps
a dedicated transform per sticky node and publishes generation-checked
constraints indexed by scroller. The render thread applies the rounded local
displacement after the scroll sum. A live fling samples the built-bounds
clamped offset that the frame shows.

The UI uses the presented transform for hits. It evaluates laid sticky
offsets for window rectangles and AccessKit. AccessKit visits the affected
sticky nodes during the existing scroll sync and only emits changed nodes.
Recording keeps the subtree of a sticky node available across the scroll
interest band. A scroll-only commit keeps the same constraint table.

The seeded scenarios cover later inset changes, nested scrollers, containing
block and viewport geometry, and sticky rows after list rebases. The live
scenario removes a scroller during a fling and checks that the retired
constraint and hits disappear. The cold compositor oracle recomputes shifts
from ancestor chains and compares them with the properties sampled for the
shown offset. The edge probes follow Chromium’s
`cc/trees/sticky_position_constraint_unittest.cc:242`–`405`.

Both broken variants were run and removed.

- Using the owner target put the live transform at `88.0` logical px in
  the built-bounds scenario. The expected transform in that fixture was zero.
- Skipping rounding moved the retained glyph transform to `-3.6999998`
  logical px at scale 1.25 and failed the `-4.0` assertion. It also sent
  an AccessKit box with a fractional device-pixel displacement.

Additional claims were `crates/gui/src/layout/mod.rs`, `crates/gui/src/value.rs`,
`crates/gui/src/lib.rs`, `crates/gui/src/focus_selector_tests.rs`, and
`crates/gui/src/text/ranges.rs`. The last two changes gate tests that use
debug-only helpers so the filtered D259 harness builds in release mode.
The user also granted `docs/api/gui.txt` and `tools/api_closed_values.tsv`
for issue 750. The GUI snapshot changes add only Sticky signatures and retain
the LIST-INSET-LIVE changes to `set_alignment_overlays`. The scoped API check
passed and issue 750 was resolved.

`cargo check --workspace --locked` passed. The scoped `tools/check.sh`
passed its motion, public API, doctest, workspace check, strict Clippy and
scoreboard steps. Its recursive formatter reported differences in
`crates/gui/src/list/virtual_list/windowed/tests.rs`, filed with
LIST-INSET-LIVE as issue 753. The claimed Rust edits passed rustfmt with
module recursion disabled. Strict Clippy also verified the fix for issue 752.
After LIST-INSET-LIVE formatted the affected tests, issue 753 was resolved
and the complete scoped check passed on rerun.

The filtered release STICKY-MEASURE passed for both 1,000 and 10,000 rows.
The two tables in each run have separate scrollers. The fixture gives the
header an explicit minimum width so the typed list viewport has a
horizontal overflow range. The allocation probe warms the presentation
pool and property-delta journal before counting allocations.

| Case, at either row count | Sticky evaluations | Sticky writes | Other results |
|---|---:|---:|---|
| 120-frame vertical fling | 9,840 (82 per frame) | 54 (header only) | 0 frame allocations, UI frames, setups, unmounts, bindings and layout calls |
| 20 px horizontal wheel | | 81 | AccessKit sent 82 nodes, one scroller and 81 changed cells |
| Steady compositor frame | 0 | 0 | |

The replay kept the header pinned across all 120 presentations without a
UI grant. The const assertions hold the existing 1,752-byte 64-bit `FrameNode`
and 44-byte `TransformNode` sizes. ADR-0045 is accepted on the deterministic
gate. D259’s docs benchmark comparison and threaded 50 ms UI-busy stress
run are release checks.

The six focused tests passed with the ordinary debug runner and with
`GUI_COLD_CHECK=1`. Issue 300 was resolved after the focused and deterministic
checks passed. The changes are in the shared working tree for r1 review.

## r2 engineering report

ADR-0045 is proposed pending r2 review. Issue 300 is still recorded as
resolved in the guard ledger. The guard can reopen tasks, and its issue
commands can resolve or rehome open issues. It has no command to reopen a
resolved issue. The two r1 review findings remain tracked here for verification.
Additional claims in r2 were `docs/failure-classes.md` for class 35,
“Constraint construction against reference,” and `docs/engineering.md` and
`docs/adr/README.md` for the corresponding status entries.

Before changing live construction, the new layout-derived oracle failed
plain and under `GUI_COLD_CHECK=1` for both review findings. The 150 px box
landed at y=-20 with the old constraints and the reference expected y=0.
The top-padded case landed at y=0 with the reference at y=20. The end-padding
case landed at y=0 with the reference at y=-10. The margin probe also failed.
It landed at y=0 with the reference at y=-15. The cold compositor rejected
all four in its committed parent-chain rebuild comparison.

Live construction now uses the scrollport content box, contracts the cage
by the sticky box's used margins, and reduces the logical end inset on an
over-constrained axis. The containing block's direction selects the
horizontal end. The original padding-box rendering clip still clips the
recording. The seeded nested scenario varies port padding and opposing
insets, and the rebase scenario computes its expected position through the
independent reference. Debug publication carries reference geometry derived
from the layout boxes. Release publication retains the live constraint only.

`.bottom(…)` now adds a bottom inset to a chain, including chains that
start with `Sticky::top(…)`. Use `Sticky::default().bottom(…)` for a
bottom-only inset. `.right(…)` was already chainable. The
provisional hit snapshot now resolves sticky during snapshot construction.
Axis-based skipping is deferred. D259 counts all entries in the active
scroller and the clamp already skips inactive inset calculations.

Release STICKY-MEASURE again passed for 1,000 and 10,000 rows. Each
120-frame fling ran 9,840 sticky evaluations and 54 writes with zero
UI frames and zero frame allocations. The horizontal wheel changed 81
sticky cells and sent 82 AccessKit nodes. Steady frames had zero sticky
evaluations and writes.

The scoped `tools/check.sh` passed, including the workspace check,
public API snapshots, generic-edge scan, strict Clippy and scoreboard.
The r2 API diff changes only `Sticky::bottom` and preserves the shared
list API entries. The final code passed all 12 focused tests both plain
and with `GUI_COLD_CHECK=1`. The working tree is ready for r2 verification.
