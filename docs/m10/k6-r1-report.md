# K6 lean, round 1

The shadcn tabs list now accepts only triggers, with the model's key type carried through root, list, triggers and panels. A text trigger takes its visible label. A custom trigger (including an icon-only one) takes its accessible name as an argument. Compact lists give each trigger a fit slot. Full-width lists stretch across the tabs and give each trigger an equal fill slot. Both modes support keyed rows. Select builds the viewport with a typed column, and its content layout accepts keyed item and separator slots. The held viewport, layer and scroll controls share a non-generic construction path through `Parts`. Group labels receive their node reference from the group scope.

The calendar picker had two labels outside their groups. They now name their respective groups. The tab call sites in the docs, stress scene and parked app use the mandatory label. The APP manifest block is preserved. PORT-menu has the concrete K6a negative fixture. Peer rationale is in [the K6 note](../research-2026-11-30-k6.md).

| Evidence | Result |
| --- | --- |
| Class 7, misplaced parts | Before the API change trybuild reported “Expected test case to fail to compile, but it succeeded” for an ungrouped label. Afterward all three fixtures passed, rejecting the ungrouped label, a panel returned from a tab list and a trigger constructed without its label. |
| Classes 4 and 8, keyed layout | A seeded sequence of 24 swaps of numeric keys checks accessible order, selected identity and 60-pixel trigger widths in a 246-pixel list. Existing focus and mount probes also pass with Lay::each. |
| Class 18, bound appearance | D118's live scheme switch matches the independent target-scheme mount. |
| Slice scenarios | 7 primitive and 21 shadcn tests passed, both plain and with GUI_COLD_CHECK=1. The select scenario includes an item and separator emitted from one keyed row. |
| Visual verdict | Four slice demos scored 98/100 overall. Tabs recovered from 94 with unconditional fill to its previous 97 with compact fit. The compact-width scenario checks that a longer label receives a wider trigger. Select demos scored 98, 98 and 99. CalendarSystems scored 98. |
| Local workspace check | All-target locked build, shadcn Clippy, dependency bans and static scoreboard passed. The shared check exited 1 on formatting in S9B's gui/src/styled.rs and gui/tests/decoration.rs and formatting/Clippy diagnostics in FIELD-REC's gui/tests/poc_fieldrec_c1.rs, poc_fieldrec_c2.rs and poc_fieldrec_c3.rs. |
| Legacy slice sites | 13 before and 13 after, via python3 tools/score.py --family slice. |
| Interaction counts | All eight cases in `tools/score.py --measure` passed with zero regressions. |
| GATE build observation | Incremental dev build of the docs example, cargo build --locked -p shadcn --example docs. Elapsed 20.79 s, user 21.80 s, system 2.21 s. Other tasks were building concurrently. This is an operational timing, unsuitable for a baseline comparison. |

The compiler is the referee for the scope contract. The pre-change acceptance of the invalid fixture demonstrates that the test detects the missing restriction. K6 reuses the existing cold referee and adds no engine state, runtime ownership, scheduling, replay, fault or resource contracts.
