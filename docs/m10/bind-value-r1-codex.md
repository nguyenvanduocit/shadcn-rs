# BIND-VALUE round 1 independent Codex review

**Verdict — FAIL**

**IMPORTANT — An equal-value write can silently mutate live state.** At `crates/gui/src/component/once.rs:165`, `UseModel::set` reads the current value to skip equal writes. The getter invocation at `crates/gui/src/component/once.rs:148` inherits the handler's execution context. Untracking suppresses subscriptions but supplies no getter-purity check. The existing debug write check at `crates/gui/src/reactive/runtime.rs:1828` returns immediately in that context.

I ran `equal_write_runs_impure_getter` in the temporary integration target `poc_bind_value`, plain and with `GUI_COLD_CHECK=1`. Inside a scope, the repro creates an unrelated signal initialized to 0 and mounts `Bind::<i32>::value(move || { elsewhere.set(9); 4 })` with no callback. Calling `model.set(4)` returned normally. Both runs failed the subsequent assertion with `equal write changed live state`, actual 9, expected 0. The debug runtime should identify the getter and reject its write before mutation, including when equality evaluation invokes it outside a rendering phase. A regression should exercise that path and inspect the signal after the fault.

## Verification

- `cargo test --locked -p gui --lib component` passed plain and cold, each with 124 passed and one ignored. These tests include disposal inside the getter and late writes after disposal.
- `cargo test --locked -p gui --test seeded` passed all 12 tests in both modes. At `crates/gui/tests/seeded.rs:61` the generator builds its expected label from the caller edit and compares it with frame content. In a separate probe I captured 10 at setup, changed the caller to 20 and ran a cold-checked frame. The check succeeded while the actual text still read `Some(10)` in both runs. The independent label comparison detects that discrepancy.
- A two-consumer scenario passed plain and cold. Changing the inactive dependency ran zero bindings. Changing the active dependency or switching branches ran two. After the switch, changing the old dependency ran zero. A steady frame also ran zero.
- A mounted text scenario passed plain and cold. A refused proposal called the callback once and left the label alone. An accepted proposal called it once and updated one binding. Repeating that value ran zero callbacks and bindings. A subsequent getter panic preserved the displayed 2 and the next caller edit displayed 4.
- The string caller at `crates/primitives/tests/blocks.rs:416` supplies a concrete owned string. This resolves the conversion at its source. The ambiguity of an untyped `.into()` does not require a change to the bind API.
