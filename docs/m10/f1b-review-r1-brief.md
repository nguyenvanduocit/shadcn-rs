Code review of a Rust UI toolkit (nothing security related). The area is its speculative-frame check, which runs a frame in a separate copy of engine state and discards it.

Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. The change under review is the uncommitted diff on top of commit e7c9e49 that belongs to task F1b (ADR-0035). Other uncommitted work belongs to other tasks; ignore it:
- K4a: crates/gui/src/component/control*, plus its own parts of component.rs.
- SCROLL: crates/gui/src/compositor/*, window.rs.
Those tasks may briefly break the build. If that happens, wait and retry. Known red, not this task's:
- compositor tests slow_frames_yield_to_input and past_the_last_recovery_* (SCROLL, in progress);
- process_state failures on component/control.rs (K4a);
- clippy errors in component/control/tests.rs (K4a).

Read-only, with one exception: you may create ONE regression test file, crates/<crate>/tests/repro_<your-tag>.rs, run it, and delete it. No git writes, no cargo clean. Use CARGO_BUILD_JOBS=4.

Read first: docs/adr/0035-an-engine-value-ends-in-the-world-that-made-it.md, all of it, including D1–D5, the tiers T1/T2/T3 and "As built". Then read the ADR-0034 sections it supersedes.

Claims of this change:
1. **D1.** Any value whose drop does engine work is held as `Ends<T: Ending>` (engine/ends.rs). Its teardown runs in the world that made it:
   - in place, when that world is running;
   - moved whole to the live release queue, when the value is live and a check is running;
   - memory freed only, when its world has expired.
   Converted types: layout binding::Node, NodeInteraction, the Hub node, Waiting, HubEntry, TrackersScope, Pipeline Closing, FocusRoot WindowEnd, RootEnd, Scopes (Leaving), and the views' Gone and Handle. LiveDrop is deleted. A views Handle now holds Rc<Inner>, so the whole value moves.
2. **D2.** The obligations lint keeps only the Guard, Plumbing and Test classes. A Plumbing body that does engine work fails the lint. Only release.rs and ends.rs may call when_live.
3. **D3.** Runtime::dispose refuses, inside a check, the disposal of any live node of any kind, and reports it as a Foreign fault. The only exception is a disposal inside reactive::retiring, which wraps exactly two engine re-run sites in component.rs: render's each_to_completion, and Root::poison's teardown of a failed render. An explicit Pipeline::close, Root::close or Scope::dispose of a live node inside a check therefore faults.
4. **D4.** WorldRefCell and LogCell lend only through with / with_mut / try_with / try_with_mut; no guards. A check opened during a lend is refused (Dropped(BORROWED)).
5. **D5.** Page::data is private and read through Page::with. World ids are process-wide (engine::world()) in every build.
6. **Cost.** Teardown of 10k interactive leaves, dropped live: 29.0 → 26.2 ms and 80,002 → 70,001 allocations. Dropped inside a check: 55.1 → 30.2 ms, with no signals leaked (420,006 before). Steady-frame allocations are unchanged.

YOUR MAIN JOB: judge whether the class "a check owns, drops or replaces something it did not make, or a check changes later live behaviour" is now closed by construction at tier T1 (any code). For a pure app, also judge T2, where V2 is the oracle. Each finding must name its tier. A T3 path (an impure app) is IMPORTANT only if it breaks T1. Single-site nits are secondary.

Areas to examine:
- **Ends routing.** Values made in a check that escape to live, which should free memory only and touch nothing. Live values dropped in a check, moved whole: is anything left behind? Ordering of queued live ends, and ends that queue more work. Ends dropped during unwind, or during the release queue's own run.
- **Plain Drops that still do engine work.** Is there any type the lint cannot see? Examples: a Drop behind a generic, in primitives or shadcn, or in a closure captured by a kept callback.
- **retiring.** Can app code reach a retiring scope, or can retiring cover more than the two engine sites? Does Root::poison's teardown really belong there?
- **The D3 refusal.** False positives that stop legitimate pure apps. Real paths that bypass Runtime::dispose, such as dispose_index or a cascade.
- **Lends.** Re-entrancy inside with_mut, a nested check, and panics inside a lend.
- **Cost.** The hot path for steady frames and for checks.

EVIDENCE: an IMPORTANT finding needs file:line for each step, a regression test given in full, and the output of running it. Without a run it is at most PLAUSIBLE. Tiny numeric differences are NITs. Tag each finding systemic, architectural, long-term or minor, and name its tier (T1, T2 or T3).

You may run:
- cargo test -p gui --test fork_r19 --test fork_r18 --test fork_r17 --test fork_doom --test fork_owns_only_its_own --test obligations --test cell_fields --test teardown_cost
- cargo test -p gui --lib -- engine:: reactive:: list:: (plain, and again with GUI_COLD_CHECK=1)
- your one repro target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Confirm your repro file is deleted. Be concise.
