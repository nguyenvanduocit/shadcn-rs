# [guard:K4b r1] Review brief: K4b, every element attribute takes a value or a closure

Code review of a Rust UI toolkit (nothing security related). Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style, uncommitted working tree. Read AGENTS.md and docs/adr/0026-a-component-runs-once.md (K4b row in docs/plan-2026-11-21.md).

## Rules
- READ-ONLY on the repo, except that you may create one repro file at crates/<crate>/tests/repro_k4b_<you>.rs (or a #[cfg(test)] module file you then delete). No git writes, no cargo clean, never delete anything under target/. CARGO_BUILD_JOBS=4, one cargo command at a time.
- Other agents edit the tree in parallel (F1b: engine/reactive/fork). Review only K4b's claims.
- Every IMPORTANT finding needs: the code path (file:line) + a test you RAN that fails. Without a run repro, mark it PLAUSIBLE.
- Tag each finding systemic / architectural / long-term / minor. Tiny numeric differences are NITs.

## Claims to verify
1. Every attribute setter on Node (crates/gui/src/element.rs, one private `Node::attr` ~l.1100; Attrs/AttrOp/Common::fix ~l.260) takes `impl IntoValue` (fixed, closure, source or signal). Last setter wins (a fixed value after a closure drops the closure).
2. A bound attribute runs per node in crates/gui/src/layout/attrs.rs through `Tracked` (layout/binding.rs) under the node's resolve mark: a signal it reads invalidates that node's resolve only. 0 mounts, 0 renders, 0 layout, 0 paint for an attribute-only change.
3. A changed value rebuilds that node's behaviour (layout/patch.rs resolve_own) and the a11y delta sends that node alone (ADR-0021). Writing the same value sends nothing.
4. Inherited flags (disabled, inert, dormant, pass_through_all) reach the subtree as a changed parent does, including when bound.
5. A panicking bound closure keeps its last value; the cold check reuses it. Every scenario step matches a cold rebuild (GUI_COLD_CHECK=1).
6. A check (fork / cold frame) runs its own copy of the binding and writes no live state; the next live write runs the live binding once.
7. Unchanged bound attributes cost nothing extra (allocation parity with fixed).
Tests: crates/gui/src/access/bound.rs (9 tests). Callers changed: list/virtual_list.rs, motion.rs, primitives/src/stepper.rs, shadcn/src/button.rs.

## Hunt for
- Attributes that miss invalidation or a11y delta in some path (focus/tab order when `disabled`/`inert`/`tab_children_reversed`/`active_descendant` flip; hit testing for `pass_through_all`; roles changing).
- Binding identity across keyed `each` moves, remount, unmount (stale bindings, leaks, bindings that keep running after unmount).
- Live/cold divergence, ordering with the frame phases, re-entrancy (a binding that writes a signal).
- Setters whose old semantics changed silently (e.g. aria_pos_in_set two args, Toggled from bool).
- Perf on the 1,000-row flip: ~1 alloc/node for the rebuilt behaviour — is a full behaviour rebuild needed per attribute change?

## Report
Verdict PASS/FAIL; findings with class, file:line, repro test name and its output. Write your report to /tmp/m10/k4b-<you>-r1.md.
