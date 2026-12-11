# TREE-GREEN-2 round 3 · Issue 990

**FIXED.** The unchanged round-two repro now observes an unscripted clock when it releases the job after `replay()` returns. The two retained lifetime tests also verify the process seed after clean completion and after a setup panic. The active-replay control confirms that a job running inside the replay still sees its scripted clock and recorded seed.

`execute` installs the drop guard before spawning the replay UI thread. On exit the guard marks that session ended with a release store. Each membership lookup checks the same flag with an acquire load. See `crates/gui/src/field/replay.rs:667`, `:185` and `:176`.

The following test output was identical with `GUI_COLD_CHECK` unset and with `GUI_COLD_CHECK=1`. Both runs used `SHADCN_RS_AGENT=TREE-GREEN-2`.

```text
test job_leaves_membership_when_replay_returns ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

test field::replay::tests::a_job_that_outlives_its_replay_reads_the_process_clock ... ok
test field::replay::tests::a_job_that_outlives_a_replay_whose_setup_panicked_reads_the_process_clock ... ok
test field::replay::tests::a_replays_clock_reaches_only_its_own_threads ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 2257 filtered out
```

**PASS**
