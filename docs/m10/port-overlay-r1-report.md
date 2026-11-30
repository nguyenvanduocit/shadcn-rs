# PORT-overlay round 1

The family started with 112 legacy sites. `python3 tools/score.py --family overlay` now reports zero. Dialog, alert dialog, sheet and drawer take their title at construction. The title can be bound text. Each root owns its trigger, surface and branded panel builder. Popover and hover card require their trigger and panel, and tooltip requires its trigger and body. Closed force-mounted popovers dock in flow with their contents hidden. The root declares the deferred layer, including when an explicit popover anchor is replaced.

## Verification

- All 53 primitive overlay scenarios passed plain and with `GUI_COLD_CHECK=1` on run-once fixtures, including their accessibility snapshots. The 16 unit tests in the dialog, drawer, toast and tooltip modules also passed in both modes.
- The D134 scenario changes a mounted dialog's modal policy and exercises accessibility, outside hit testing, focus trapping and release, Escape and outside dismissal under both policies. The scenario checks the dialog node ID across the policy change and passes plain and cold.
- The form flow checks focus trapping and return, Escape, retained input and a toast after submit. The exit-revival flow checks the input node ID when a dialog reopens 50 ms into its exit. A third flow changes the scheme on a mounted tooltip and checks its node ID and colour. All four flows pass plain and cold.
- Updating a loading toast to a success previously changed the action's node ID. The new regression checks the focused action's identity, updated label, changed surface class and replacement handler.
- The nested drawer regression checks the provider height at 200, 100, 200 and 0 pixels. Before the fix, removing the last drawer left the provider at 200. The stale drawer capture exception was removed from the component lint, which passes.
- The overlay harness measures dialog, tooltip and toast open and close. The registry includes the requested LAYER-POLICY and PORT-menu commands. With the title mounted in the dialog's presence row, the release harness counted zero new component setups on open and one unmount on close, resolving issue 183. Release open binding counts are 12 for dialog, 4 for tooltip and 13 for toast. D139 accepts these as the floor and closes issue 185. The separate frame-write scenario compares otherwise identical pages with four and 64 background rows. Opening each of the three overlays wrote the same number of frame entries at both sizes, plain and cold. When a tooltip flips at the viewport edge, its arrow now waits for the resolved placement. This removes one unmount on open and reduces rendered nodes from three to two. All three opens have zero setups and zero unmounts.
- All four trybuild fixtures passed. They cover a missing dialog title, an orphan popover panel, a dialog panel passed to a sheet and a panel from a different dialog root.
- The nine dialog, alert-dialog and popover unit tests, nine initially-open scenarios and six relevant callback tests passed plain and cold. The docs, app and stress examples compiled. Clippy passed for the primitives and shadcn libraries with `--no-deps -D warnings`.
- The final neutral/light Vega verdict scored 100/100 for each of the 15 demos on the eight family pages. The tooltip-only verdict after the arrow change also scored 100/100.

## Scoreboard

The first combined `python3 tools/score.py --measure --flows` run overlapped GUI layout compile errors. It reported 18 cases, four failed commands, four of six plain flows and six of six cold flows. Its one regression was the dialog binding change from eight to the 12 accepted by D139. The retry at `7497a56a` exited zero. All six flow targets passed plain and cold. All 45 measure cases ran, including the slice harness, with zero failed commands and zero regressions. The shared test count was 2,902. Issue 186 is fixed. The aggregate verdict shown by the scoreboard came from a 22-hour-old full-gallery report. The scoped verdict above covers these edits.

## Shared callers

The authorized sidebar edit changes the tooltip import and the menu-button caller in `crates/shadcn/src/sidebar.rs`. Its tooltip owns the trigger and body, uses right placement and tracks whether the sidebar is collapsed. The overlay calls in `callbacks.rs`, `initially_open.rs`, `chat.rs` and `message_scroller.rs` compiled before the first handback to PORT-menu. PORT-menu migrated its flow to the required-title dialog API. PORT-overlay then received the two shared test files back for the remaining callers.

APP issue 115 is resolved. Shadcn exports `visually_hidden` and `Hidden`. The docs and app command palettes now use the dialog's visually hidden, accessible header. Customer and questionnaire dialogs bind their titles to the selected record and current question, respectively.

The orchestrator launched the single Codex port review. The changes are uncommitted. The completion row awaits the acceptance checks and review.

## Round 2

The independent review reproduced two regressions in the public styled APIs. Both reviewer scenarios failed before the fixes, plain and with `GUI_COLD_CHECK=1`. A third scenario failed in both modes when the pointer left a disabled tooltip.

- Dialog and sheet accept a boolean, signal or closure in `.modal(...)`. A bound value drives both the primitive's D134 layer policy and the retained backdrop's visibility. Drawer supports the same inputs and its three-valued `DrawerModal` policy, including `TrapFocus`. Its backdrop follows the primitive's nesting rule. The fixed-policy path still mounts only the requested backdrop. Tests toggle the public policy, check accessibility modality and compare panel and scrim node IDs across toggles.
- Alert dialog always traps focus and shows its backdrop. Dismissal passes through its existing veto callback on each Escape. A scenario changes the callback's signal while the same alert is open, first vetoing and then allowing dismissal.
- The tooltip records pointer presence while disabled. Losing focus or leaving the trigger closes it when the other input is absent. Pointer departure cancels a pending open and clears the hover grace area. The public tests cover re-enabling with focus or the pointer still on the trigger, and after either has left.
- All 10 styled overlay flows and 53 primitive overlay scenarios passed plain and cold. The 11 drawer and tooltip primitive unit tests, six styled dialog unit tests, six affected initially-open scenarios and three tooltip callback tests also passed in both modes. All four compile-fail fixtures matched. Both the shadcn library and the flow test passed Clippy with `-D warnings`.
- The dialog and tooltip verdict scored 100/100 on all five demos. The cold harness measured 12 dialog, 4 tooltip and 13 toast bindings on open. All three measured zero setups and zero unmounts, within D139.

`python3 tools/score.py --measure --flows` exited zero at `7497a56a`. All 45 cases ran with zero regressions and zero failed commands. Twelve flows passed plain and cold, including the ten overlay flows. The release harness matched the cold D139 counts. `python3 tools/score.py --family overlay` reports zero legacy sites.
