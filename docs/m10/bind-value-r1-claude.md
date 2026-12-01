# BIND-VALUE round 1 · Claude review · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repros `repro_bvc.rs` and `repro_bvc2.rs`.

## IMPORTANT 1: a write's base depends on the order of sibling watches

This is open issue 226, and it is architectural.

**The code path.** In `once.rs`, `update` (~185) reads `get_untracked()`, which calls the getter live (~135, 139–152). `set` (~165) compares against that same live value before it calls `on_change`.

**The repro.** Two counters both run `watch(bump) → n.update(+1)`. One is bound with `Bind::model(bound)`. The other uses `Bind::value(|| bound.get()*2).on_change(heard.set)`. Plain and cold gave the same results:

| Child order | `heard` | Text after |
|---|---|---|
| model counter first | 23 | `n 11`, `n 22` |
| getter counter first | 21 | `n 22`, `n 11` |

The text shown is right in both orders, but `on_change` depends on the child order. The integration test `components a_model_is_kept_by_the_component_or_bound_to_the_caller` panics at `components.rs:202` with 23 against 21.

**Decision needed (architect).** A write's base is either the last shown value, which gives 21 in both orders, or the live value, in which case ADR-0026 has to say so.

**Proposed new failure class.** "A write's base read live, not as shown."

## Checked and correct

- **A refused write** keeps showing `n Some(20)` with 0 bindings and one `on_change`.
- **An accepted write** costs 1 binding. An equal-value write is a no-op. A steady frame costs 0.
- **A branch in the getter** is followed correctly. Two consumers cost 2 bindings. An unrelated signal costs 1.
- **A getter panic** keeps the last value and recovers.
- **A getter that writes a signal** raises no fault. That matches the existing `text_bound` behaviour, so this change didn't introduce it.
- **The cold check** calls the getter but writes nothing live. The cold check alone missed the snapshot bug, which is already issue 127. The seeded expected-label check is the independent referee.
- **Disposal:** the borrow is released, and the instance is rechecked afterwards.
- **`Bind::<String>::value("x")`** compiles.

## NIT

`Bind::value(x)` no longer infers `T`, so a generic consumer has to write `Bind::<T>::value`. The failure is a compile error, not a silent one.

## Out of scope (filed)

- Two shadcn wrappers still take a plain `T`: `MenuEntry::checked(bool)` (`dropdown_menu.rs:612`) and `questionnaire.rs:870 with_value`. This is filed for K8-PORT.
- On the legacy path, the getter now runs inside the props borrow (`component.rs` ~595, 651). That belongs to K8.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `--lib component` | 124 passed, 1 ignored |
| `--test seeded` | 12 passed |
