# POPFIX round 1

Issue 152. Both parts of `Positioning::Over` now take `NodeRef`. Layout
resolves the anchor in the declarer's placed subtree and the item in the
layer's own layout tree. ADR-0037 §3 records the missing-target fallbacks.
Select registers each mounted option's text reference for its lifetime.

| Failure class | Evidence |
|---|---|
| 7, 8, 9 | `open_layer_drops_removed_alignment_anchor_even_when_its_key_returns` removes an anchor under `show`, mounts a same-key replacement while the popup stays open, and checks actual horizontal displacement. |
| 3, 19 | The same scenario requests the new reference, then issues a late placement with the disposed mount's reference. It also removes the layer part. |
| 11 | The expected offset comes from the fixture's padding and mount state. Running the original key lookup on the pre-change local GUI library failed at step 2, with 20 px displacement against an expected 0 px. |
| 12, 18 | The scenario also runs cold. The structural generator's layered removal/redeclaration script now places a popup against the removed child and gives its replacement a fresh reference. |

The other failure classes concern callbacks, setter ordering, lints, resources,
threading or workload contracts outside this placement change. The peer note
is [POPFIX research](../research-2026-11-30-popfix.md).

The identity scenario, the styled select's selected-text geometry test,
both primitive item-aligned geometry tests and all 26 shadcn slice tests
passed plain and with `GUI_COLD_CHECK=1`. All three seeded identity tests
passed, including the two deliberate faults. Rustfmt passed on the changed
Rust files.

The final `score.py --measure` reported 26 cases, zero regressions and one
failed command. LAY-OVERFLOW's `positioned_size_change` failed its parallel
count for 100 nodes (1007 vs 1107 layout calls), filed as issue 160. The
initial card conversion failure (issue 159) cleared on the slice retry.
`tools/check.sh` failed on concurrent docs example compilation, formatting
and Clippy findings outside these changes. Dependency bans passed. The
command output is in `docs/m10/popfix-check.log`. No commit was made.

## Round 2

D132 makes references caller-owned. The reviewer's owner-issued name followed
the child across `show` with offsets of 20, 0 and 20 px. Layout and
accessibility now use the same frame index for the first live carrier.
Exit copies relinquish their names. A duplicate is reported once per
continuous conflict, including across a full rebuild. Missing alignment
parts use their documented fallbacks without emitting diagnostics.

A bound positioning has a placement tracker on its layer root. Changing only
the target signal schedules a frame and moves the popup 20 px. A panic goes
to the turn arbiter. Both live and cold layout hold the last position, and a
subsequent change to the failed read wakes the layer.

The tests reproduced the original missed wake and accessibility's choice of
the second carrier. Mutation checks used actual frame geometry. Disabling
the placement memo guard left a reattached layer part at 0 px instead of
moving it 20 px. Restoring key lookup for missing names made the seeded
replacement scenario produce 14 px instead of −6 px at step 2. Both
mutations were removed. The structural generator now exercises both
owner-issued and per-mount names. Neither reviewer repro file remained.

All 174 selected tests passed in each mode, plain and cold, with the existing
K4GREEN referee case ignored. This includes all 77 primitive select-list
tests, 26 slice tests and three shadcn select unit tests. Focused GUI Clippy
and formatting passed. The final scoreboard exited 0 with an engine-debt
warning. The workspace check failed on concurrent changes, including the
docs marker caller and base fixture lints, filed against PORT-base. Results
are in `docs/m10/popfix-r2-check.log`. The only POPFIX change to
`motion.rs` is the line in `inert` that clears the exiting node's reference.
