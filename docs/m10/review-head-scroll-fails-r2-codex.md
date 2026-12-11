# HEAD-SCROLL-FAILS · Codex verification, round 2

**E1 — FIXED.** The live window chooses `TurnClock::Live`. It takes one instant, pins it for the turn even with a script cursor present, and passes that same instant to the field log (`clock.rs:450`, `window.rs:496`). The Scenario-driven loop chooses `Script` explicitly. Dropping the last `ScriptHold` on a previously live thread clears the cursor and restores its live clock state (`clock.rs:509`). The original offscreen repro and the overlapping-Scenario drop test both passed on macOS.

```text
test live_frame_reads_its_turn_sample_after_setup_used_a_script ... ok
test a_dropped_scenario_leaves_no_script_behind ... ok
test clock::tests::a_live_turn_reads_the_instant_it_began_at ... ok
test clock::tests::a_turn_under_a_script_reads_the_script_not_the_instant_it_began_at ... ok
test clock::tests::the_last_script_hold_to_go_returns_a_live_thread_to_live ... ok
```

**E2 — FIXED.** `rows()` compares the committed window top with the layout top minus each ancestor's independently floored scroll offset. It also retains the exact logical-position checks. A one-device-pixel error in the applied translation now fails the drawn-position assertion (`list/virtual_list.rs:3807–3827`). All four affected list tests passed in both modes.

```text
Plain
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 2252 filtered out; finished in 0.54s

GUI_COLD_CHECK=1
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 2252 filtered out; finished in 0.51s
```

**PASS**
