# BIND-VALUE round 2 Codex verification

**PASS. Round 1 equal-write finding FIXED.**

1. **Equal-write repro.** I reran `equal_write_runs_impure_getter` in debug, debug with `GUI_COLD_CHECK=1`, and release. In all three runs, `model.set(4)` raised `Bind::value getter wrote live state: signal#1` when the getter tried `elsewhere.set(9)`. The signal stayed at 0. After disabling the attempted write, the same model returned 4 and an ordinary write to `elsewhere` stored 7. The getter successfully wrote 4 to a signal created inside its own invocation.
2. **Read-only scope.** The callback is invoked through `BindGetter::read` at `crates/gui/src/component.rs:394`. The mounted path reaches it through `UseModel::with` at `crates/gui/src/component/once.rs:148`, including tracked and untracked reads, binding evaluation in live and cold frames, and the reads for set and update. The legacy calls also use `read`. The guard at `crates/gui/src/reactive/runtime.rs:2091` preserves the reader and restores the enclosing restriction on unwind. By source inspection, ordinary release signal reads acquire zero additional flag checks. Each callback getter invocation pays for scope entry and exit. Signal allocation records the scope and mutation checks it before changing the value.
3. **Live-value referee.** Each seed mounts both sibling orders at `crates/gui/tests/seeded.rs:41`. The referee advances its own caller value from the generated delta. For model-first order it includes the direct sibling's increment in the base, and for getter-first order it uses the preceding value. It checks the actual proposal against twice that base plus the delta. The same-turn unit test at `crates/gui/src/component/once.rs:242` also passed with two accepted increments taking 10 to 12.
4. **Round 1 behavior.** My two-consumer probe observed two bindings for an active change or branch switch and zero for an inactive dependency or steady frame. Both labels showed 6 after the final edit. A mounted getter panic preserved the displayed 1 and the next caller edit displayed 3. Both probes passed plain and cold. The component tests for refused writes, disposal during a getter, and writes after disposal also passed in both modes.

| Required suite | Plain | With GUI_COLD_CHECK=1 |
| --- | --- | --- |
| gui library, component filter | 126 passed, 1 ignored | 126 passed, 1 ignored |
| gui seeded integration tests | 12 passed | 12 passed |
| gui library, reactive filter | 82 passed, 2 ignored | 82 passed, 2 ignored |
