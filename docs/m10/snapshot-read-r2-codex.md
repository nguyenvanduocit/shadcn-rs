# SNAPSHOT-READ round 2 — Codex verification

**PASS.** All three round-one findings are FIXED. The recreated public-API tests passed both plain and with `GUI_COLD_CHECK=1` (3 passed, 0 failed in each run). I removed the temporary test file after both runs.

| Round-one case | Verdict | Observed in both runs | Permanent regression coverage |
| --- | --- | --- | --- |
| 1. Root text constructed inside `Scope::new().run` | FIXED | Writing 2 raised the stale-snapshot fault for `app`, named the signal `child owner` and identified the read at line 15, column 81 of the repro. The signal still held 1. | `snapshot_scope_run_in_a_body` exercises the same synchronous owner change and rejected write. |
| 2. Notification after an in-place change from 1 to 2 | FIXED | The signal method, single-input free trigger and two-input free trigger each faulted on `inner cell` at the original read site (29:61). The two-input call collected the unrelated signal first. Graph equality held after rejection. Its effect count stayed at 1 and rose to 2 on the next valid notification. | `snapshot_free_trigger_rejects_all_notifications_atomically` covers the multi-input case, graph cleanup and subsequent delivery. The seeded tests also exercise the method form. |
| 3. Caller and menu dormancy in both setter orders | FIXED | For each setter order, (open, caller dormant) produced 0 layers for (true, true), 0 for (false, false), 0 for (false, true) and 1 for (true, false). Each case used a freshly mounted kept panel. | Both `snapshot_menu_preserves_caller_dormancy_*` regressions also switch the gates on a live panel and check the layer count after each change. |

The [pre-fix run](snapshot-read-r2-red.log) records failures of the scope, free-trigger and two menu regressions. The permanent tests passed on this tree in both modes.

## Dormancy and release counts

`Menu::content` installs its existing visibility binding on the independent `dormant_when` attribute. The caller still owns `dormant`. The layout reader calls `attrs.dormant()`, which ORs the two stored inputs directly. The styled dropdown uses `open_content` under its structural visibility control. Both setter inventory tests passed, including the closure invocation of `dormant_when`. [Attributes](../../crates/gui/src/element.rs) · [Layout reader](../../crates/gui/src/layout/patch.rs) · [Inventory](../../crates/gui/src/access/bound.rs)

| Release interaction | Setups | Unmounts | Bindings |
| --- | ---: | ---: | ---: |
| Menu open | 0 | 0 | 22 |
| Menu highlight | 0 | 0 | 4 |
| Menu submenu | 0 | 0 | 22 |
| Tooltip open | 0 | 0 | 4 |
| Tooltip close | 0 | 3 | 1 |

The release `menu_measure` and `overlay_measure` harnesses produced these counts in both runs.

## Sweep fixes and generator

- The chart selects its branch by mark kind, series count and crosshair presence. The hovered view selects by row index, displayed series count and crosshair configuration. Dot positions, tooltip anchor bounds and displayed values remain reactive. Both chart tests passed in both modes. Resizing from 180 to 280 and changing the hovered value from 10 to 32 kept the tooltip node, displayed 32 and added zero setups and zero unmounts. [Chart](../../crates/shadcn/src/chart.rs)
- The scroller takes an untracked initial item as the mounted row’s fallback. Its computed reads the current items and row index on subsequent changes. All six module tests passed in both modes. [Message scroller](../../crates/shadcn/src/message_scroller.rs)
- The tooltip arrow item contains the side and four foreground channel bit patterns. The builder reconstructs the channels with `f32::from_bits` and consumes the item directly. The open-tooltip scheme-change scenario passed in both modes. [Tooltip](../../crates/shadcn/src/tooltip.rs)
- Each `Rows` holds its own `next_row: u64`. Fork cloning copies the value and mounting advances the local counter. All three `cell_fields` tests passed in both modes. [Row control](../../crates/gui/src/component/control.rs)
- The live seeded graph test and all 16 tests matching `snapshot_` passed in both modes. The referee derives expected faults from the retained bodies, input indices and read choices. Its 32-step streams exercise computed, synchronous scope, owned and detached reads, collection length and iteration, and both notification forms. The broken-variant test requires a mismatch for each of seven omitted read paths, a skipped method notification and a free trigger missing its second input. All nine were detected. [Reactive generator](../../crates/gui/src/reactive/tests.rs)
