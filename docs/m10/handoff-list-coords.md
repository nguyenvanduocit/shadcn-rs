# Handoff: LIST-COORDS

This is an engine-lane task with a cap of 3 rounds. It covers issue 721. It starts after FRAME-SLOT commits, and it must
land before RELEASE (release criterion R6).

## Canonical design

- **D266:** the design note `docs/m10/design-2026-12-09-list-coords.md`. It gives the contract, the six red tests, the
  four independent referees and the generator plan.
- **D267:** the performance-dx-lead's conditions, which are acceptance criteria:
  1. A one-row shift re-places the entering row plus at most 2 containers. This holds the same at windows of 5, 50 and
     500 rows, in both directions. It makes 0 offset writes. Accessibility sends only the entering row, the removal
     and the list container.
  2. `offset_writes`, `access_sent` and `rebases` join `FRAME_EXACT` in `tools/score.py`. Any rise is a REGRESS.
  3. The measured value replaces D263's ceiling of 17 placements.
  4. The harness runs with accessibility on and asserts the exact accessibility count.
  5. A new case scrolls within the window without crossing a row. It places at most 1, with 0 rebases.
  6. The shift cases show 0 rebases.
  7. The cost of a rebase frame and the message-scroller bench are recorded, not gated.

## Process (engine lane)

1. If the note's peer section is not enough, add to it in `docs/research-2026-12-09-list-coords.md`.
2. Write the red failure-class tests first. Extend the list-window seeded generator, so that every step matches a cold
   rebuild.
3. Prefix cargo with `SHADCN_RS_AGENT=LIST-COORDS`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
4. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

The windowed list uses a typed column with a keyed pivot and 1/64 px row advances. Reconciliation resolves
the pivot against mounted rows before layout. The committed coordinate snapshot follows retained keys
through splices and reorders, and the cold frame copies it. The list measures into the same extent units.
Item alignment retains the part's offset from its row when a new coordinate band is selected. The legacy
layout keeps its compact coordinates. The window record keeps the relative viewport distance alongside
the new integer top so the existing clamping and legacy paths can use the same plan.

Before the change, the filtered FRAME-SLOT shift repro placed 14 nodes and changed all four retained
paint-space boxes on this checkout. The fractional fixture advanced by 20.3 px and failed the exact
1299/64 px extent check. These were run before implementation. The generator now covers fractional
advances, height and width edits, prefetch changes, removing and swapping the anchor, and the original
wheel, jump, resize and splice operations. Dedicated checks exercise the bounds and rebase rate over
8,000 rows of travel in a million-row model, and compare screen positions across different origins.
Item-aligned opening is exercised in dedicated scenarios at scales 1, 0.75 and 2. A fling with a late
commit and item-aligned opening are still outside the generated operation stream.

| Fixture | Placements | Offset writes | Accessibility changes | Rebases |
|---|---:|---:|---:|---:|
| Signed-reach shift, both directions at 5, 50 and 500 rows | 4 | 0 | 3 | 0 |
| In-window 0.25 px wheel, same painted pixel at scale 1 | 1 | 1 | 0 | 0 |
| In-window 4 px wheel, visible scroll at scale 1 | 53 | 1 | 1 | 0 |

The shift fixture holds V at row 513 and moves the compositor's requested reach from one side of the
viewport to the other. Both rows of the accessibility delta and the removal reported by the AccessKit
consumer are counted. The harness pins D263's placement ceiling at 4 for the 512..517 → 513..518 case.
The three D267 keys are exact scoreboard keys. Per-frame walk visits for the shifts were 12, 102 and
1,002 at 5, 50 and 500 rows. Rebase jump cost is recorded separately from the ratchet. Placements were
12, 102 and 1,002, with one offset write and one rebase in each case.

Release acceptance remains open. Issue 730 records the visible-wheel discrepancy. The frame stores the
scroll translation in descendant window-space boxes, and AccessKit needs the updated container transform.
The visible-wheel count is diagnostic and is excluded from the measure baseline.
Issue 731 records a first -500 px compositor wheel that exposes the blank lead in a 96 px viewport at
row 500,000 before the UI receives the impulse. The ignored `list_coords_first_upward_impulse` test was
run explicitly and reproduced that failure.

The targeted `message-scroller` release bench ran at 1-minute loads of 6.13 and 6.64 on a 10-CPU machine.
Steady p95 was 0.01 ms in both runs, with 0.30M instructions and 25 allocations in each. Script p95 rose
from 48.85 ms to 67.13 ms (+37.4%, issue 734). Both runs exceeded the existing script and commit budgets.
The shared checkout advanced from FRAME-SLOT to GUI-MONO-1B between the runs, which limits attribution.

The scoped `tools/check.sh` passed motion, public API, doctests, formatting, and the scoreboard ratchets.
The final run also passed workspace type-checking after GUI-MONO-2A cleared the transient build
failure in issue 735. All-target Clippy remains blocked by lints in GUI-MONO-2A's
`crates/gui/tests/mono_erasure.rs` and `crates/gui-pbt/tests/reactive_graph.rs` (issue 736).
The filtered `list_coords` scenarios and the frame counter harness passed plain and cold. The final
property generator passed 150 cases in each mode with the retained-box, extent, and bounds assertions.

Additional claims are `crates/gui/src/layout/patch.rs`, `crates/gui/src/layout/engine/mod.rs` and
`crates/gui/src/layout/engine/typed.rs`. The guard recorded issues 730, 731, 734, 735 and 736 in `docs/issues.tsv`.

## r1 continuation

D270 separates an owned list's input target from its drawn offset. Placement publishes the built
vertical range with the scroll node. The compositor keeps exact pending motion against the logical
end, then clamps the sampled position for drawing and hit testing. The UI plans from the target
using the existing scroll outbox and draws from its own built range until the replacement window
commits. §2.4 of the design note records this contract.

The first upward impulse test reproduced the blank lead before the change. It now verifies that
the compositor and the UI resolve the same built row and that the list owner receives all 500 px
of the impulse. If taking the target retires the shown row before dispatch, the click is dropped.
The late-commit test compares the exact fixed-point pending delta on either side of the commit
and the owner's eventual position within one list extent unit. The disposal test verifies that
the retired scroller leaves no pending delta. The generator now exercises a first impulse after
rest, a fling across the main-frame grant cut, and item-aligned opening.

The shift harness counts the entering subtree and adds two container placements. It measured
four placements at 5, 50 and 500 rows in both directions, with zero offset writes, three
accessibility changes and zero rebases. The measures row records 4 as the exact ceiling.
The 0.25 px wheel remains gated. The visible-wheel case remains diagnostic under SCROLL-SPACE
(issue 730) and still measures 53 placements.

Continuation claims are `crates/gui/src/app.rs`, `crates/gui/src/compositor/{mod,compose,scroll,tests}.rs`,
`crates/gui/src/layout/frame.rs`, `crates/gui/src/paint.rs`, `docs/m10/design-2026-12-09-list-coords.md` and
`docs/m10/measures.tsv`.

The ten filtered LIST-COORDS tests, FRAME-MEASURE, the existing million-row input-order test,
and 150 generated cases passed plain and with `GUI_COLD_CHECK=1`. The scoped `tools/check.sh`
passed, including workspace type-checking and all-target Clippy. Issues 731 and 736 are fixed.
No commit was made.

## r2 engineering report

All three band-floor regressions failed before the fix, plain and cold. From data offset
12,000,000 px, the 40,000 px impulse stopped at 11,967,016 px instead of 11,960,000 px.
The 132-step burst and step 55 of the repeated 600 px wheel both stopped at 11,967,016 px
instead of 11,967,000 px.

The committed scroll range now carries both logical endpoints in exact motion units. The
list's leading endpoint is its first built row's coordinate minus the estimated extent before
that row. Wheel routing, UI delta ingestion, compositor sampling and motion replay at a commit
use this range. Paint still clamps to the built range. The regression cases compare the
eventual absolute list position with the input sum, and failure class 34 records the rule.

In r1 the first press was dropped because dispatch took the outstanding scroll and refreshed
before activation. That refresh retired the row under the pointer, so the stable slot and
component identity checks declined the stale click. D274 gives the press an effect. It stops
the presented scroll generation at the drawn edge before refresh, and the owner keeps the net
motion to that edge. The rewritten test failed before the change, settling at 11,999,500 px
with the held edge at 11,999,904 px. It now checks the held offset, that the same row stays
mounted, and that a second press activates it.

Additional claims are `crates/gui/src/compositor/motion.rs`, `crates/gui/src/interact.rs`, and
`docs/failure-classes.md`.

The million-row generator varies starting position, impulse length, and the split between
bursts before a commit and steps with commits. The mixed-height generator checks retained
paint-space boxes after upward shifts, splices and reorders when every surviving pivot can
keep the window in band. Its whole-row and top-alignment checks use 0.5 px in logical space. A 9-row
case showed a painted bottom of 200.675 px for a 200 px viewport at 1× scale. The check
removes the measured device-pixel floor from the painted bounds before comparing alignment.
The short-viewport test checks the two-band coordinate limit. The measure harness uses the
agent selected by its caller.

All 13 filtered LIST-COORDS tests passed plain and with `GUI_COLD_CHECK=1`, along with
the short-viewport alignment, million-row input order and pan-after-jump tests. The 150
mixed-height cases and 16 million-row rebase cases passed in both modes. FRAME-MEASURE
reported four placements per one-row shift at each window size, zero shift offset writes,
three accessibility updates and zero shift rebases. The gated 0.25 px wheel placed one node
and wrote one offset. The visible-wheel diagnostic still measured 53 placements.

Scoped `tools/check.sh` passed the motion referee, public API checks, doctests, workspace
type-checking, formatting, gui-pbt Clippy and the scoreboard ratchets. GUI all-target Clippy
failed in GUI-MONO-1D's uncommitted test at `crates/gui/tests/mono_erasure.rs:875` on
`clippy::arithmetic_side_effects`. Guard issue 740 records the failure for that task.
Strict Clippy on the GUI library passed separately. The work is uncommitted.
