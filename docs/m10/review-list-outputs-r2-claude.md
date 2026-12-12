# LIST-OUTPUTS r2: Claude verify

Saved by the orchestrator, because the reviewer agent cannot write files.

**Verdict: PASS.** All four round-1 items are FIXED, and the #879 change is in scope and correct. No new hunting.

The round-1 repros for M1 and P1 were rerun unchanged and pass; the repro file has been deleted. The `list_outputs::` tests pass 16/16, both plain and cold.

| Item | Result | Evidence |
|---|---|---|
| M1 | FIXED | The one-shot Row repro now gives `stick=End offset=2100 follows_tail=true`. Round 1 gave Free, 1900 and false. ADR-0054 §2.2 now states the rule: programmatic one-shots keep follow permission, and only `set_stick(Free)` or `follow_tail(false)` clear it. Test: `class37_one_shot_preserves_follow_permission`. |
| M2 | FIXED | The new `replay_tail` generator (`list_outputs.rs:890-992`) covers: a 17 px estimate against a 24–29 px pitch; last-row targets, so end space is above 0 and the spacer is checked against the model; `then_end` with an exact fit, a shrink, fit+1 and fit+20; and a wheel during a Row hold. It judges from the frame and the test's own model, and counts owner runs exactly. The engineer reports that the broken engine variant (`EndSpace::at` returning Natural for Some(0)) fails SEED=1. A read-only reviewer cannot rerun that check. The tail generator is a fixed six-step script with seeded parameters, which is acceptable for this scope. |
| P1 | FIXED | `follow_tail(true)` with `set_end_space(40)`, after leaving and returning, gives `after append=2040 stick=End end_space=40`. Round 1 gave 1940 and Free. The contract-tests line is now complete: message_scroller (8 tests), flow_content (3), structure, cold_focus_within, and `a_followed_tail_stays_in_view_as_rows_arrive`. |
| N2 | FIXED | The `ScrollHandle::reset()` doc now opens with "Clears [`Self::follow_end`]" (`scroll.rs:499`). |
| #879 | In scope, correct | This is a one-line fixture fix in `shadcn/tests/flow_content.rs`. `y` now projects through `gui::testing::window_bounds`. The old code read content coordinates (4434 vs 269), but its assertions compare window ranges. |
