# MSG-SCROLL round 1 Claude review (finished on the round 2 tree after a rate-limit stop)

**Verdict: PASS** (saved by the orchestrator from the reviewer's reply). No IMPORTANT finding open on the round 2 tree.

## Found on the round 1 tree, FIXED in round 2

Turning tail follow off while at the end left the scroll handle holding the end, so a later growth of the last row still
dragged the reader (two owners of one hold: the list's state and the handle's `end.1`). `ListState::follow_tail(false)`
changed only `s.follow`; the handle kept its end hold from `keep_at` (`scroll.rs:582-606`), so `ScrollHandle::wanted`
returned `i64::MAX`. Reachable through MessageScroller `set_props` turning `auto_scroll` off (chatcn
`voice/transcript.rs:298`). Repro (temporary `crates/gui-pbt/tests/repro_msgscroll_claude.rs`, deleted): round 1 plain and
cold `gap 0 -> 0 (expected -16)` FAILED; round 2 plain and cold `gap 0 -> -16` ok. Round 2 releases the hold in
`follow_tail` (`virtual_list.rs:2162-2182`); `end_jump_then_wheel_away_and_back` covers it.

## Round 2 checked (reviewer's repro, 7 cases, plain and cold, all pass)

Follow off at the end then growth (−16); follow off and jump again in one update then growth (−16); `scroll_to_fraction(1.0)`
one-shot (−16); follow on then growth (0); follow turned on later at the end then growth (0); jump and growth in one update
(0, then free −16, then jump again 0); an `on_layout` hook growing the last row in a later pass of the jump's frame (0).
Task tests: `gui-pbt --test virtual_list end_jump a_one_shot_end_jump_releases_before_growth` 6 passed; the two shadcn
scenarios passed; the 150-case generator ran on the round 1 tree only (build volume briefly full).

Issue 770: one consistent rule — `device_snapped` floors the scroll offset (`geometry.rs:488-499`, applied at
`place.rs:904`); the test checks the exact logical 24 px and the window position against that floor; not loosened.
Generation and input carry unchanged (`hold_end_y` writes no offset, `laid_out` records the exact clamped position). No
per-row work added. Other `keep_at` callers set no end hold.

## PLAUSIBLE (filed to CHATCN)

chatcn `observability/log_tail.rs:282-299` and `marketing/hero_terminal_agent.rs:263` call `scroll_to_end()` on row-count
change with follow off; it is now one-shot as documented, so a later growth stops short. Switch them to `follow_tail(true)`.

## NITs (filed to MSG-SCROLL-GEN)

1. `ResizeDuringEndJump` builds its own fixed scenario instead of composing with the case's ops.
2. No `Op::Follow(bool)` in the generator; class 37 holes are covered only by fixed tests.
3. The frame stamp is a wrapping `u32` (`reactive/runtime.rs:3377`); practically unreachable.

## New failure class

Proposed and added as class 37, "A latch that outlives its reason", in docs/failure-classes.md.
