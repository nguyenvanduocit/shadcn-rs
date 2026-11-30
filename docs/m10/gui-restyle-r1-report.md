# GUI-RESTYLE round 1

D143 moves the parent's read into the placed node's style resolve. A conditional
override starts from the child's current writes on each replay, so releasing it
reveals the current fixed or bound value. The component root uses the existing
fallthrough cache in component.rs.

## Hunks

- element.rs and value.rs append a Restyle operation even on a fixed node.
- layout/binding.rs counts a tracker wake, holds the last resolved style after
  a contained panic, and freezes the replay on a leaving row. The cold snapshot
  can hold the replay output or individual child writes. On first-run failure,
  the child writes supply the fallback style.
- tests/restyle.rs covers conditional viewport height, nested text roots, layer
  placement, mixed setters, changing dependencies, cold isolation, disposal,
  exit and revival, panic recovery, debug purity, and toggle work.
- testing.rs generates fixed and bound leaves, including component roots. A
  seeded signal controls a parent width. tests/seeded.rs toggles it independently
  of edits to the tree model and checks the frame and component render count.
- docs/research-2026-11-30-gui-restyle.md records the consumer-side subscription
  and compares it with render-time fallthrough.

## Red runs

All nine initial restyle scenarios failed plain and cold before the engine
change. The fixed viewport stayed at 42 px on override, revival stayed at 18 px
instead of 36, and late placement rendered a component. The mixed-write,
disposal, nested-root and toggle cases observed zero binding wakes instead of
one. Neither the panic nor the illegal write ran when its signal changed.
The original exact PORT-form test failed with a 67.29006 px responsive child.

Two additional cases exercised the eager variant after implementation. Its
first-run panic removed the viewport, and its cold-isolation case lost the
live wake. Seed 0 with one iteration failed the independent cold check in
frame 2. Seven nodes kept old widths (37–127 px) when the cold result was
177 px. The variant ran only in the opted-in test process and was removed.

## Counts

The release toggle harness measured one binding, zero setups and zero
unmounts. The steady frame measured zero bindings. The scenario checks that
the toggle resolved one node and rendered zero components.

One-off minimal scenes used the same binary and caller code, switching only
the eager fixed-node path. Each process measured the stats delta across mount
and the first frame. Sonner also opened one toast with a static class.

| Scene | Eager setups / unmounts / bindings | Tracked setups / unmounts / bindings |
|---|---|---|
| Carousel, two slides and arrows | 1 / 0 / 86 | 1 / 0 / 86 |
| Button group, two text parts | 0 / 0 / 6 | 0 / 0 / 6 |
| Sonner with styled toast | 0 / 0 / 13 | 0 / 0 / 13 |

The live-state write fault follows the workspace's debug purity contract,
as confirmed by the orchestrator. An all-build write guard for every binding
would require a separate architectural decision.

## Verification

Plain and `GUI_COLD_CHECK=1` each passed the 11 restyle scenarios, all 16
default structure seeds, the 29 binding unit tests, and 120 component unit
tests (one existing ignored test). The exact PORT-form scenario passed in
both modes with `--include-ignored --exact`, including focus retention and
restoration of the 70 px width. Workspace `cargo check` and targeted
`cargo clippy -p gui --lib --test restyle --test seeded -- -D warnings` passed.

The shared `score.py --measure` run completed 52 cases with zero regressions
and zero failed commands. Counts (setups / unmounts / bindings) matched the
20:16 baseline for base/scheme-switch (0 / 0 / 9), overlay/toast-open
(0 / 0 / 13) and overlay/toast-close (0 / 7 / 0). The release toggle harness
ran separately. Its measures.txt registration belongs to the orchestrator.

## Round 2

Stopped at the architect handoff condition. A control row can splice multiple
physical roots. Its lifetime is the latest finite exit anywhere below those
roots, including descendants in deferred layers (control.rs, `row_exit_until`,
and presence.rs, `exit_until`). Motion records each mounted node's own exit in
`NodeState::exit`. Looking up the root NodeId alone misses a fade supplied by
a descendant, even for a row with just one root.

Layout's `exit_roots` maps a leaving owner to stamped root slots. The stamp
is installed by `leaving_copy` after the lifetime decision, and the index
stores visibility membership rather than subtree exit deadlines. A component
at a row's root can also stamp the physical node with its own instance owner.
An O(1) row query requires maintaining the row's aggregate deadline as its
mounted descendants resolve, move, or disappear. This introduces the ownership
path between mounted motion and row lifetime reserved for architectural review.

### Independent fixes

The 64-child regression measured 68 live render nodes against a baseline of
4 before the fix, plain and cold. StyleBinding now drops the replay tracker
when the closure reads no dependencies. The memo remembers whether its ops
include a restyle, so a changed child write can trigger a fresh tracked replay.
With the fix the same scene retained 4 nodes. Replacing one static operation
with a reactive one cost one binding on toggle and zero on a steady frame.
A second test checks newly introduced reads when only the child height changes.

HeldNode and StyleBinding::held now document that a panicking restyle holds
the whole resolved style. The generator selects fixed or bound width
independently of plain div or component root, and selects width or padding
for the parent override. All 13 restyle tests and the default 16 structure
seeds passed plain and cold. Workspace cargo check passed.

### D144 implementation

The architect amended D143 to allow a walk on leave. In component/presence.rs
and component/control.rs, commit nominates an output with a finite fixed exit
or any opaque style write. Its owner stays frozen with a pending deadline.
Revival cancels that leave even before layout reports.

Layout/write.rs follows each nominated owner's placed roots, including their
deferred layers. It looks up each mounted node by NodeId and reads its resolved
user style. The D058 report carries the longest finite duration. Presence adds
it to the row's original leave time. An owner with no placed exit ends in the
same frame. Layout/patch.rs applies leave_style to the user result immediately
before motion sampling. The replay memo and the cold snapshot both keep the
pre-layer style. Leaving copies still apply inertness and ownership stamps.

### Failure and generator evidence

Before the D144 changes, the six directed tests in seeded.rs and the generated
exit script all failed plain and cold. The parent and descendant exits lost
their owners immediately, the identity restyle lost its compositor fade, the
removed exit retained its owner, and revival before layout lost the instance.
The cold replay scenario also lost the fade on its first exit frame.

The generator shuffles seven row shapes and varies the deadline and whether
the row revives. Each step checks owner cleanup, node identity, motion and the
deadline against the scripted clock. A separate scenario mounts the same
description in two places and checks the two owners' different deadlines.
Two panic scenarios exercise a queued restyle on the leaving pass and a
previously panicking replay held across leave and revival.

Seed 0 rejected both temporary mutations. Ignoring opaque ops in may_exit
disposed the parent-supplied exit at the start of its fade. Writing the
promoted animation into the frozen memo disposed the identity row on frame
one, also failing the fixed-exit scenario with GUI_COLD_CHECK=1. The generator
detected the latter through the owner-lifetime assertion. Both mutations were
removed before the final runs.

### Removal cost

The test-only counter in layout/write.rs counts live layout calls across the
removal frame. The control and bound scenes differ only in the height setter.
Neither declares an exit.

| Rows removed together | Fixed height | Bound height | Extra passes |
|---:|---:|---:|---:|
| 1 | 1 | 2 | 1 |
| 64 | 1 | 2 | 1 |

The orchestrator received the result for the performance-DX lead's ruling.

### Verification

Plain and cold runs each passed all 13 restyle tests and all 11 seeded tests.
The exit referee checked owner lifetime one nanosecond before the deadline
and at the deadline. The binding, component and presence unit filters passed
in both modes, as did the exact field-orientation and carousel auto-height
repros. Workspace `cargo check --locked` and targeted gui Clippy passed.

`python3 tools/score.py --measure` completed 55 cases with zero count
regressions and zero failed harnesses. The release restyle toggle is registered
in tools/measures.txt.
