# HEAD-SCROLL-FAILS r1: merged findings

Codex: FAIL (docs/m10/review-head-scroll-fails-r1-codex.md). Claude: PASS (3 NIT).

## To fix in r2

E1 [IMPORTANT, Codex, run repro] `crates/gui/src/clock.rs:420`: `Turn::at` decides "scripted or live" from the
thread's script cursor. A `Scenario` created and dropped on the UI thread during a live window's setup
(`Scenario::create` installs the script, app.rs:2930) leaves the cursor, so the live grant's recorded instant
(window.rs:489–493, 934) is discarded and the next live frame reads 0 ns (repro: frame read 0ns, setup
finished at 306 ms). The format-4 log then differs from what the live frame read. Fix at the boundary: the live
loop pins the instant it records; only a Scenario/Scheduler driving the turn selects the script — the choice
comes from the caller, not ambient thread state (and a dropped Scenario must not leave a script behind: check
its Drop). Add Codex's repro as a red→green test (it is in the Codex report; make it an in-crate or
`crates/gui/tests/` test, not a poc_ file).

E2 [NIT, both] `crates/gui/src/list/virtual_list.rs:3792-3808`: `rows()` cancels `applied`, so the four list tests
no longer check where a row is drawn. Keep the logical assertion and add the drawn bound
`0 <= drawn - logical < 1/scale` (D257) against the independently floored logical offset, as
`windowed/tests.rs:2311` does.

E3 [NIT, Claude] `clock.rs:421`: `Turn::at` and the public `scripted()` use different predicates (the latter counts
a replay in progress). After E1, make them one rule or say in a comment why they differ.

E4 [NIT, Claude] class 38 in docs/failure-classes.md: mention that under a script `field::turn(at)` must not record
an instant the turn did not read.

## Filed, not fixed here
- A row asked for is drawn up to 1 device px lower and a press at y=0.25 hits row 399 instead of 400
  (Claude, run repro, public path). Extends issue 976; filed for the architect to re-rank.
