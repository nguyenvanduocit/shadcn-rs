# PORT-menu round 1

The menu family has **zero legacy sites**. The last ten were in the navigation shell and its model adapter. The earlier checkpoint had 89 sites.

## Port and verification

- Dropdown, context menu and menubar build their roots once. Their trigger relations and visual states are bound, and each panel opens in a structural branch with tracked placement. A submenu has a nested layer and focus scope. The menubar and the demo page columns use typed layout.
- Dropdown, context menu and menubar have distinct root, trigger, panel and row types. A submenu supplies its own trigger and panel scope, and a radio group supplies the selection model. All eleven compile-fail fixtures passed. They cover orphan parts, a radio item outside its group and the K6a context panel under a dropdown root.
- Decorating a caller's dropdown or context trigger preserves its name and handlers. The APP account and activity menu tests use those names directly and passed plain and cold. APP owns issue 112 for the other component families.
- All 64 primitive scenarios passed plain and cold, covering keyboard and pointer input, timing, focus, submenu dismissal, accessibility and the toolbar. The new disposal test reproduced a disposed-signal panic when the open callback removed its owner. It passes after checking the level before continuing to focus the content.
- The styled focus and direction scenarios passed plain and cold. Switching the scheme and opening a submenu preserved both the parent panel and trigger node IDs, changed the mounted panel's fill, and recorded zero additional setups or unmounts.
- Both flows passed plain and cold with the final dialog constructor and FOCUS-CHAIN commit `7497a56a`. The dropdown → dialog → toast flow restored focus to the original trigger. The ⌘K flow ran the selected command.
- All eight affected initially-open scenarios and both affected callback scenarios passed plain and cold with the final overlay signatures. This includes the drawer's initial snap point and the caller's click handler on the popover trigger.
- Targeted Clippy passed for the libraries, primitive scenarios, direction tests and measurement harness with warnings denied.

## Measurements and demos

The release harness recorded the following counts. The normal and cold debug runs matched.

| Interaction | Setups | Unmounts | Bindings |
| --- | ---: | ---: | ---: |
| Open dropdown | 0 | 0 | 21 |
| Move highlight | 0 | 0 | 4 |
| Open submenu | 0 | 0 | 21 |

`tools/measures.txt` now registers `cargo test -q --release --locked -p shadcn --test menu_measure -- --ignored --nocapture --test-threads=1`.

Vega light verdict scored **100/100** for each of ContextMenuDemo, DropdownMenuDemo, MenubarDemo and NavigationMenuDemo. All four matched their reference dimensions with 0.0% differing pixels under the verdict tolerance. Navigation preserved S9C’s zero list gap and the 8 px padding applied to the supplied link look.

## Navigation and issue 184

The original repro skipped Link 0 because the viewport’s owner was node 9 and its keyed trigger was node 4 outside that subtree. D137 gives a deferred layer a tracked Tab target anywhere in the frame. The navigation root now keeps one deferred layer and binds its target to the selected trigger’s existing accessibility `NodeRef`. The viewport stays mounted across item switches, and only the selected panel changes.

The primitive forward and reverse Tab-order repro passed with the local TAB-AFTER-REF implementation. The exact command `cargo test --locked -p primitives --test menus a_viewport_shows_the_open_panel_and_its_tab_stops_follow_the_trigger` passed once normally and once with `GUI_COLD_CHECK=1` after the D137 API compiled. Styled tests also passed in both modes for initially open inline and shared panels, replacement of a complete panel, and switching the open item. The switching test checks the viewport node ID, the new Tab target and activation of the second link.

The navigation compile-fail fixture passed plain and cold. It rejects six calls, including orphan links and content directly under a root. Issue 184 is tracked by TAB-AFTER-REF.

## Shared acceptance score

`python3 tools/score.py --measure --flows` exited **1** on the shared checkout at `7497a56a`. All six flows passed plain and cold. All measurement commands succeeded across 45 cases. The score counted 2,901 tests and zero menu legacy sites.

The sole `REGRESS` belongs to **PORT-overlay**. Opening its dialog increased from 8 to 12 bindings. Decision D139 accepts 12 as the new floor for the mounted dialog's live style bindings. This run still compared against the earlier value of 8. PORT-menu's open, highlight and submenu measurements matched the table above. No engine case regressed.

The port is ready for its independent Codex review. The orchestrator owns the completion row at commit, after TAB-AFTER-REF.

## Round 2

Both review findings reproduced before the fixes, plain and with `GUI_COLD_CHECK=1`.

- **Prompt Input selection (class 18).** After selecting Claude Sonnet 4.5 or High, the menu closed and the trigger still showed GPT-5 or Medium. The composer now binds each trigger's text to the same signal as its radio group. Two scenarios exercise the actual composer, select each option, and check that the menu closes, the chosen label appears and the old label disappears.
- **Navigation panel ownership (class 7, K6).** The reviewer's nested-menu probe compiled with an outer panel's link in the inner panel. Each panel body now receives its own invariant lifetime. A link carries that lifetime through groups and into its owning body. The compile-fail fixture covers the reviewer's ordinary-child placement and insertion into a group with a different panel lifetime. The navigation demo uses those groups for its existing grids.

The two selection scenarios, both styled navigation tests and both navigation compile-fail fixtures passed plain and cold. The compiler rejected the nested placement at `.child(misplaced)` and required the two lifetimes to match for the grouped placement. Targeted Clippy passed with warnings denied for the shadcn library and docs example. The menu family still has zero legacy sites.

The Vega light verdict scored **100/100** on PromptInputDemo, ModelSelectorDemo and NavigationMenuDemo. Each matched its reference dimensions with 0.0% differing pixels under the verdict tolerance.

`python3 tools/score.py --measure --flows` exited **0** at `7497a56a`. All 45 measurement cases ran with zero failed commands and zero `REGRESS` entries. Menu open, highlight and submenu again used 21, 4 and 21 bindings respectively, with zero setups and unmounts. Round 1's PORT-overlay dialog regression did not recur against the updated baseline.

The shared run counted 9 flows at startup and recorded **12 passing plain and 12 passing cold**. At completion the files contained 2 menu flows and 10 overlay flows. The score also displayed a cached 22-hour-old full-gallery verdict of 85/100 against a floor of 96. The three affected demos were judged afresh above.
