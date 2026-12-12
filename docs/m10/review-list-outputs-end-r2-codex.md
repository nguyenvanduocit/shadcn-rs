# LIST-OUTPUTS-END round 2 verification

| Round-one repro | Result | Observed plain and cold |
|---|---|---|
| `publish_only_the_room_that_was_laid_out` | **FIXED** | A requested 40 px for B and C cancelled it in the same layout walk. The event trace was `[("request", 40.0), ("cancel", 0.0)]`. B's watcher received zero updates. |
| `published_manual_room_matches_the_change_to_the_settled_range` | **FIXED** | At row 700,000, requesting 134,217,728 px published exactly 67,108,863.984375 px. The frame's scroll maximum increased by 67,108,864 px at a fixed viewport top of 19,600,000 px. The 1/64 px difference is within the rounding tolerance for the frame's `f32` endpoint. |

The setter converts manual room to bounded extent units. The plan carries those units into the virtual tail. Layout checks that the current plan was taken before publishing its spacer as `f64` pixels. A sibling can change the next request while the current pass still reports the room it applied. [Publication](../../crates/gui/src/list/virtual_list.rs#L3272) · [Plan validation](../../crates/gui/src/list/virtual_list.rs#L3478)

The seeded referee covers both failures independently. Odd seeds vary the sibling jump and requested room, verify that both commands ran, check the middle viewport's 60 px of travel, and require its complete publication history to equal `[0.0]`. Steps 35–39 supply explicit request and expected-value pairs for the conversion boundary, a second saturated request, fractional rounding and removal. The referee checks the published value and derived range exactly, measures the change in the frame endpoint separately, and counts owner runs from changes in the model. [Sibling fixture](../../crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs#L241) · [Boundary cases](../../crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs#L957)

I reran the two reviewer repros, both named regression tests and the seeded generator on macOS, plain and with `GUI_COLD_CHECK=1`. All five passed in each mode. I removed the temporary repro file. The pre-fix generator runs are the engineer's recorded evidence: seed 1 observed the spurious history `[0, 192, 0]`, and seed 0 detected a 1/64 px range error at step 36. [Handoff](list-outputs-end-handoff.md#reproductions-and-generator)

PASS
