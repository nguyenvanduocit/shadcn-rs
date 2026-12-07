Code review of a Rust GUI library (repo /Users/firegroup/projects/shadcn-rs, uncommitted working tree). This is a VERIFY-ONLY task: check whether two earlier review findings are now resolved. Do not look for unrelated issues.

Read-only, except ONE test file `crates/primitives/tests/repro_codexf17v.rs` that you create, run with `cargo test -p primitives --test repro_codexf17v` (CARGO_BUILD_JOBS=4), and delete at the end. Do not change git state, run cargo clean, or touch other files.

The earlier findings, with their full test code, are summarised in /tmp/m10/f1-codex-r16.md. The complete test code is in the final report of paseo agent 8968f814-7865-4aa4-8292-7059d23ebaa7 (mcp__paseo__get_agent_activity, limit 2).

Finding 1 (two tests). A logged map's read lent a reference to a live value with interior mutability (`ForkMap<u8, Cell<Option<gui::Root>>>`), and a nested `ForkSlab` inside a `ForkMap` carried one check's write into the next check.
Claimed resolution: values of ForkMap/ForkSlab must now implement the sealed trait `gui::engine::ForkValue`. That trait accepts Copy types, `gui::engine::Copied<T: Copy>`, `Rc<dyn Fn()>` and audited engine states. Both earlier tests should therefore fail to compile.

Finding 2. A standalone `gui::Root` captured by a closure in a `[Fresh]` Vec stayed mounted after a disposal failure in the check.
Claimed resolution: disposal now continues past a failure, with each item dropped separately, and only a runaway sets items aside. `Root::new` registers its unmount with the current scope or window. Regression tests are in crates/gui/tests/fork_owns_only_its_own.rs:
- a_standalone_root_a_faulted_check_held_unmounts_with_its_owner
- a_root_a_runaway_set_aside_unmounts_with_its_scope
- a_root_made_in_a_window_unmounts_as_it_closes_though_pinned

For each test of each finding:
1. Re-create the earlier test, run it on the current tree, and paste the output.
2. Answer RESOLVED / NOT RESOLVED / CHANGED. A compile error counts as RESOLVED only if it comes from the ForkValue bound itself; quote the error.
3. Say whether the named regression tests cover the scenario.
4. Try one or two close variants that still compile. Examples: another interior-mutable wrapper behind an allowed type, or an `Rc<dyn Fn()>` whose closure captures a `Cell` and is called inside the check to change live data. Report whether those reproduce the original problem.

Final answer: a short table (test, result, output excerpt), then the variants. Confirm the test file is deleted.
