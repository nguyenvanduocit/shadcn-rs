# POPFIX r2: Claude verify (reviewer subagent, 2026-11-30)

**PASS.** No IMPORTANT regressions.

| # | Item | Status | Evidence |
|---|---|---|---|
| 1 | An exiting carrier answers no ref | FIXED | `inert` clears `semantics.node`. With a 400 ms exit, the popup returns to offset 0 and `labelled_by` is empty, plain and cold. |
| 2 | Two carriers: one report, and layout and access agree | FIXED | Both sides use `Frame::ref_index`, which takes the lowest frame index. One "multiple live nodes" line is printed over two frames. |
| 3 | Tracked positioning, frame due, only that layer re-placed, panic contained | FIXED | `Tracker::run(.., need::PLACE, ..)` is at `binding.rs:165-213`. With two bound layers, changing A leaves B unread. A panic holds the last placement, and the next read recovers. |
| 4 | The generator attaches owner-issued refs, and a broken lookup is caught | PARTLY | The refs are attached. The key-lookup mutation is caught by the scenario's fixed offsets, per the engineer's log; this verify did not re-run it. The generator still compares live against cold, so r1 NIT 1 (class 11) stays at NIT level. |
| 5 | The reuse condition is needed | FIXED (by reasoning) | `reattaching_layer_part_with_identical_geometry_replaces_memoized_origin`: with the guard disabled it gives 0 px instead of 20 px, per the engineer's log. |
| 6 | No per-frame stderr noise | FIXED | No "target missing" output remains, and `slice --nocapture` prints 0 `gui:` lines. |

## Runs

All of these pass, plain and cold:
- `k4green_identity`: 8 tests.
- `--lib layout::referee`: 11 tests, plus 1 ignored.
- `--lib layout::frame`: 1 test.
- `select_lists`: 77 tests.
- `slice`: 26 tests.
- `--lib select::`: 3 tests.

## Note

`select_lists::a_combobox_popup_holding_focus_gives_it_to_the_trigger_as_it_goes` now prints one "multiple live nodes carry NodeRef" line. That is a real duplicate ref in the combobox fixture or in the primitive. It was filed for the combobox's owner.
