# BIND-COUNT round 1

D140 makes the existing `bindings` count include each input-mode, layer-policy, tab-after and position closure run. All four use `PhaseBinding::evaluate`. The increment follows the cached-value return, matching the placement in `Tracked::update_over`. This changes accounting for a run, including a run that panics.

## Regression evidence

The new scenario mounts an input and an independently bound layer. A steady frame costs zero. Locking the input costs one, including zero for its layer sibling. For 32 seeded pairs of source values the expected count is the number of fields that changed since the preceding step. The test compares that count with the live frame report.

The scenario failed before the fix. Removing the counter again reproduced the same failure both plain and with `GUI_COLD_CHECK=1`: the lock frame reported zero, expected one. Restoring the line passed both runs.

The bind_count, layer_policy and text_input_mode test files and the affected components scenario passed plain and cold (19 tests in each mode). Each updated harness assertion first failed with its observed new count.

## Release binding counts

| Case | Before | After | Closure runs |
|---|---:|---:|---|
| relocate/four-flips | 0 | 4 | Each change of `floating` runs the deferred position closure once. The content retains its state. |
| layer_policy/four-flips | 0 | 4 | Each change of `mode` runs the mounted dialog's policy closure once. |
| text_input_mode/lock-0 | 0 | 1 | Locking the editor runs its read-only closure once. |
| text_input_mode/lock-1000 | 0 | 1 | The same lock runs the same closure once with 1,000 idle siblings. |
| overlay/dialog-open | 12 | 13 | Opening mounts the dialog content and evaluates its bound layer policy once (`primitives/src/dialog.rs`, `Dialog::content`). |
| menu/open | 21 | 22 | Opening mounts the root panel and evaluates its deferred position once (`shadcn/src/dropdown_menu.rs`, `mounted_panel`). |
| menu/submenu | 21 | 22 | Opening the child mounts a second panel and evaluates its own deferred position once. Highlighting a mounted row still costs four. |

The complete release run returned 52 cases and zero failed commands. Against the 19:28 pre-change measurements, seven of the 27 cases reporting `bindings` increased as listed above. The other 20 matched, including typing in the table and form at zero. Partial runs during concurrent port edits were excluded from this comparison. The D140 rows record the measured binding value for each of the 27 cases. The GUI test target also passed Clippy with warnings denied.
