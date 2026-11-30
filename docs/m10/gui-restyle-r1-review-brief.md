# GUI-RESTYLE round 1: review brief (engine lane, cap 3)

## Scope

Issues 208 and 209 under D143. `Element::restyle(Fn(Style) -> Style)` is now a tracked write on the placed node's style. It follows the signals it reads on a fixed node, a bound node and a component root (through fallthrough), with no remount and no focus loss. Turning a conditional override off reveals the child's current fixed or bound value. The work is uncommitted in the shared tree on master.

Read these:
- `docs/m10/gui-restyle-architect.md`: the rule, points 1 to 6, and the failure classes.
- `docs/m10/gui-restyle-brief.md`
- `docs/research-2026-11-30-gui-restyle.md`
- `docs/m10/gui-restyle-r1-report.md`, which lists the hunks.

Hunks:
- `crates/gui/src/element.rs` and `value.rs`: Restyle ops;
- `crates/gui/src/layout/binding.rs`: tracker wake count, panic hold, frozen replay, cold snapshot;
- `crates/gui/src/component.rs`: fallthrough;
- `crates/gui/src/testing.rs` and `tests/seeded.rs`: the generator;
- `crates/gui/tests/restyle.rs`;
- `tools/measures.txt`: the restyle `toggle_measure` line.

## Hunt for

- **Order (class 6).** Mixed fixed, bound and `style_mut` writes by the child, plus several parent restyles: does the parent always win on the fields it writes, and does everything else pass through? Does a child bound write that changes after the override is released show at once?
- **Nesting (class 7).** A component whose root is a component, a text root, and a layer returned as-is.
- **Dependencies (class 9).** Reads that change behind a branch, and a restyle placed later on an already mounted node.
- **Panic and fault (class 1, class 2).** The last style is held; a cold build reuses it; a first-run panic writes nothing harmful.
- **Disposal and frozen rows (classes 3/19 and 15).** No replay, no count and no fault on a dead or leaving node.
- **Cold isolation (class 12).** Does a cold build ever mark the live tracker? Is the generator's referee independent? Does the eager variant fail it?
- **Budgets.** One toggle costs 1 binding, 0 setups and 0 unmounts, and a steady frame costs 0. Static-restyle pages must not rise in mount counts, so check the report's carousel, button group and sonner table. Look for any per-node tracker cost on the many static `restyle` call sites, in memory or in count.
- **Kept versus rebuilt component outputs.** Does the op rebind on the same retained node?

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Codex names its file `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --test restyle --test seeded`;
  - `cargo test -p gui --lib binding component`.
- Classify each finding as IMPORTANT, NIT or OUT-OF-SCOPE.
- Verdict: PASS or FAIL.
