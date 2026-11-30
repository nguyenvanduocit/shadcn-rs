# FOCUS-CHAIN round 1

D135 restores keyboard focus to the dropdown trigger after an item opens a dialog, the menu closes, and the dialog closes with a toast visible. Scope opening saves explicit, held and inherited handles in priority order. Departing scopes stay available while new scopes capture their chains. The published focus paths recover the departing region even when the action focused a different item since the previous settle.

The chain-off control was the original single-target engine. All three new fixed traces failed on the last close with actual focus `None`. Their history referee expected the trigger, or the earlier live handle when the trigger had been replaced. The untouched PORT-menu acceptance test also failed at line 66. With only last-settled scope membership retained, the same-action focus-change variant failed on the same transition.

The fixed traces cover classes 3, 4, 7, 8 and 11. The generator runs 24 deterministic seeds, opening from a closing scope and closing subsets together. The referee reads the actual window focus after each settle and derives its expected handle from the test's opening history and live scopes. Opposite declaration and signal-write orders, different stack orders, four-deep handoffs and a fresh handle at the trigger's original position are exercised.

Plain and cold runs passed for `focus_chain` (four tests), the two existing `layers` scope tests, `layers_alloc`, and PORT-menu's unchanged `dropdown_dialog_toast_returns_focus_to_the_menu_trigger`. The allocation test retained zero steady-frame allocations.

All five focus module unit tests passed plain and cold. Targeted Clippy passed with warnings denied. The shared-tree `score.py --measure` ran 39 cases with zero failed commands and exited 1. Its only regression was `overlay/dialog-close` increasing from one component unmount to two. That harness toggles a standalone dialog with no inherited focus chain. Filed with PORT-overlay for attribution. Round 1 is ready for review.

## Round 2

All five review findings reproduced against round 1, plain and cold. The additional double-publish unit test also reproduced the suspected loss of the closing region on the second publish.

Only the closing scope that held focus attempts restoration. Each newly opened scope hands the focus it takes to the next scope as its opener. When an outer and inner modal open together, the outer scope chooses its button before the inner layer imposes its modal floor. The generated traces now vary independent sibling targets, declaration order, focused sibling, and modality of nested scopes. They check window focus after closing the inner scope and after closing both siblings.

The current policy supplies the explicit return target. A policy update can replace that target while preserving the recorded opener and inherited tail. Releasing a focused region's scope keeps its resolved handle while it holds focus. This layout change landed in the working tree after LAYER-POLICY committed and the guard transferred `layout/patch.rs`. Publishing a second layout before settling preserves a departed item's last known scope.

The replacement test uses 1,200 successive keyed dialogs. A unit check of the same chain builder found exactly one surviving invoker at each swap. The integration test measured these total bytes during two equal windows of 32 settles:

| Engine | Mode | Swaps 33–64 | Swaps 1169–1200 |
|---|---|---:|---:|
| Round 1 | Plain | 1,577,136 | 1,993,216 |
| Round 2 | Plain | 1,561,776 | 1,469,952 |
| Round 1 | Cold | 4,453,920 | 4,857,504 |
| Round 2 | Cold | 4,438,560 | 4,334,240 |

All 30 checks passed in each mode: nine `focus_chain`, twelve `layers`, one `layers_alloc`, seven focus unit tests, and the unchanged PORT-menu dropdown/dialog/toast acceptance test.

Targeted Clippy passed with warnings denied. The shared-tree scoreboard recorded 31 cases, zero regressions and one failed command. The eight missing cases belong to `slice_measure`. A direct release retry failed while compiling the concurrent PORT-overlay dialog migration (unresolved imports in `alert_dialog.rs` and `drawer.rs`, missing `drawer_layer` in `dialog.rs`). Filed with PORT-overlay. Those eight measurements remain unverified.
