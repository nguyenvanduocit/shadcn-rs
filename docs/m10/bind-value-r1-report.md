# BIND-VALUE round 1

## Verification

- `cargo build --locked --workspace --all-targets` passed. Two test callers needed explicit types after conversion to IntoValue. In crates/primitives/tests/blocks.rs the string argument uses `"x".to_owned()`. In crates/primitives/tests/form_controls.rs the toggle group selects `Bind::<Vec<_>>`. The affected tests passed plain and with GUI_COLD_CHECK=1.
- `cargo test -p gui --lib component` passed plain and cold, each with 124 passed and one ignored. The seeded callback counter passed in both modes with the default 16 seeds and 12 edits per seed.
- GUI Clippy passed with all targets, --locked and -D warnings. Rustfmt checked all six touched Rust files.
- `python3 tools/score.py --measure` exited 0 with 57 cases and zero measured regressions. One harness failed. The content_measure stationary-pointer tests for append and resize reported stale group labels, matching the existing PLOT-HOVER issue 220. The successful score exit therefore does not establish that every harness passed.

## Implementation and reproduction

Issue 221 belongs to the component engine. A mounted callback bind now retains the getter, evaluates it inside each consuming binding, and sends proposed writes through the existing callback. A getter may dispose its instance. The read releases the arena borrow before running the getter and checks the instance again before lending its result.

Both closure constructors failed to compile against the original API (E0308). A deliberately broken implementation accepted the getter and stored its mount-time result. The seeded display assertion failed on seed 0, step 1, expecting 7377219508542733812. The built-in cold check alone missed the stale text. The generator compares the actual frame text with a label computed directly from each generated caller edit.

The four focused component tests pass, including recovery from a getter panic, disposal during a read, late writes, a refused write, one changed binding, and zero steady-frame bindings.

K8-PORT owns the integration counter in crates/gui/tests/components.rs. Its run-once helper should take the doubled value as a getter returning bound.get().saturating_mul(2). The round 1 assertion expected labels 2, 11 and 22 after the bump and a callback argument of 21.

## Round 2

D148 fixes the write base at the caller's current value. With an initial value of 10, two accepted increments in one act produced 12. Substituting a mount-time snapshot in once::use_model made the same test fail with 11. ADR-0026 records the rule. In the integration counter, model-first order proposes 23 and getter-first order proposes 21. K8-PORT owns that test's assertion.

All callback getter invocations now enter the reactive runtime's write check while preserving the consuming binding's dependency tracker. Debug and release builds reject mutation of a pre-existing signal and name the Bind::value getter in the fault. Signals created during that getter invocation may be written. Unwinding restores the outer restriction. Ordinary signal reads acquire no additional guard or branch. Entering and leaving the scope costs bookkeeping per getter invocation. The scope applies to Bind getters, so a standalone text_bound closure still has its previous behavior.

The seeded generator mounts both sibling orders for each seed and computes each expected proposal from the caller value at that point in the turn. It also attempts a write from a getter through generated get, get_untracked, set and update calls, checks that the source kept its value, and reads it again after the fault. The release unit repro exercises an equal-value proposal, a refused write to another signal, a permitted getter-local write, the named diagnostic, and recovery.

The component suite passed plain and cold (126 passed, one ignored in each). All 12 seeded tests passed plain and cold. The focused getter fault test passed in release. Formatting and GUI Clippy for the library and seeded target passed. GUI all-target Clippy found a denied expect at crates/gui/tests/components.rs:169 in the K8-PORT counter helper. The guard recorded this separately as issue 228.
