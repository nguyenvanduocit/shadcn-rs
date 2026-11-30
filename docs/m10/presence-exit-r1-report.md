# PRESENCE-EXIT round 1

The run-once presence block now reports all four stages from Motion. The unchanged PORT-base acceptance scenario passes plain and with `GUI_COLD_CHECK=1`, including reopening a 150 ms exit before it ends. The research note is in `docs/research-2026-11-30-presence-exit.md`. The scenarios and seeded edit model are in `crates/gui/tests/presence_exit.rs`.

## Implementation

Motion samples the existing retained-row flag alongside the node's own animation. Its stage state records the transition direction, restarts entry on revival and suppresses a second completion when the node finally leaves layout. A descendant with only an entry animation finishes exit immediately while its sibling can keep playing. The same gate and after-layout queue deliver every stage. The gate permits a frozen listener, runs it under its owner, and drops delivery to a disposed owner. Naturally removed control rows with listeners keep their scopes frozen through final delivery. Input cancellation still sees the scopes as they leave.

## Red evidence

`cargo test --locked -p gui --test presence_exit` compiled and ran 11 tests before implementation, plain and with `GUI_COLD_CHECK=1`. Each run had 10 expected failures. Show, key replacement, row removal and a nested show each returned an empty log on close. An immediate exit lost both stages. The frozen row's effect stayed stopped. The 16-row batch delivered zero of 16 expected notifications. The seeded model rejected the first close at seed 1042201148. Its initial negative control detected a deliberately suppressed entry completion.

The unchanged PORT-base acceptance scenario originally failed at `crates/primitives/tests/blocks.rs:517` with an empty log instead of `[Exiting]`. A twelfth scenario reproduced a child with no exit reporting only `Exiting` while its sibling animated.

## Verification

All 13 presence tests passed both plain and cold. Targeted Clippy passed with `-D warnings`.

The batch test checks ordered transitions per key at 16 and 64 rows, a linear bound on close-frame visits and bindings, and zero steady-frame bindings. Four seeded edit scripts check real notifications against a model. Dropping the first `Exiting` trips the referee at step zero. A listener disposing its owner during an instant `Exiting` cancels the already queued `Exited`.

All 9 gate tests and all 5 dispatch tests passed plain and cold, including the per-callback panic matrix. The 21 matching presence and motion unit tests passed. The scoreboard measured 30 cases with zero regressions and zero failed commands. Setups, unmounts and bindings held their ratchets. The shared-tree scoreboard also reported its existing engine-debt warning.

## Round 2

The four review probes failed on the round-1 implementation in both modes. Replacing A mounted B before cleaning up A. A listener on the second of two rows reversed their cleanup order, in both the zero-based and one-based fixtures. A zero-duration exit reported only `Exiting` on the close frame.

Selected option (b) from the brief. Layout determines which physical nodes reached a terminal stage. After capture cancellation, the retiring scopes stay frozen through that pass. A single disposal list then runs in tree order, before the ordinary post-layout queue delivers mount hooks. Motion assigns terminal notifications to naturally retiring owners. Each one runs through the owner gate immediately before that scope's disposal. Explicitly disposed owners still drop queued stages. Zero-duration exits bypass the animated leaving pass and produce both milestones on the close frame.

The replacement test observes A cleanup before B mounted both with and without A's listener. Clearing rows 0 and 1 cleans up 1 then 0 with neither listener or a listener on 1. The independent rows 1 and 2 fixture cleans up 2 then 1. Three seeded 48-step scripts check key replacement, list insertion, deletion and reorder across multiple owners. The referee predicts cleanup from the old list in reverse placement order and each owner's stages from membership changes. Reversing the observed cleanup order trips it on the first batch.

Plain and cold runs each passed 20 presence tests, 9 gate tests, 5 dispatch tests, the PORT-base presence scenario, and 120 component tests. The component filter also selected one ignored timing measurement. A sibling cleanup disposing a listener in the same pass suppressed its queued exit stages. Targeted Clippy passed with warnings denied.

`python3 tools/score.py --measure` ran 32 cases with zero failed commands and exited 1. Against the original baseline, tab changes ran 14 bindings instead of 12 for unkept panels at 5 and 500 tabs, and 18 instead of 16 for kept panels at 500 tabs. Setups and unmounts held. The concurrent S9C trigger text-colour change subscribes both affected triggers to selection in light mode. The orchestrator confirmed S9C owns the filed regression and it does not block PRESENCE-EXIT. See the S9C row in `docs/issues.tsv`.
