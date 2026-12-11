# FIELD-OBS-OPS r2 verify (Codex): PASS

- F1 FIXED: `field_alloc_is_judged_per_interaction`; off [100,100,100,100] vs on [101,99,100,100] -> 2, which fails
  the zero budget (field_obs_measure.rs:274).
- F2 FIXED: the harness asserts lock_tries <= wakes per interaction and 0 on steady idle (:325); pool test
  `the_ui_side_tries_the_lock_only_in_a_due_wake`; the counter is `cfg(any(test, feature = "testing"))` only
  (pool.rs:79, 139, 592, 1059), so it costs nothing in a release build. Decision D386.
- F3 FIXED: `a_taller_view_is_judged_by_its_rows` accepts exactly 1,129 ops for 102 rows and rejects 1,130 and
  1,000,000; `a_list_jump_times_the_rows_that_enter` checks 11 x rows + 7 for both views.
- 4 tests, plain and GUI_COLD_CHECK=1: 8/8 passed.

Claude r1: PASS (NITs: D385 log citation, fixed by the orchestrator; the growth guard was not shown red first, which
was accepted).
