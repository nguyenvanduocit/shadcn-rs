You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- LAY-DIRTY: gui `layout/mod.rs` (except the three TAB-AFTER-REF sites), `layout/patch.rs`, `layout/engine/*`.
- PORT-overlay and PORT-menu: primitives and shadcn.

## Task

TAB-AFTER-REF closes issue 184 under decisions D137 and D138 in `docs/decisions.tsv`.

`Deferred::tab_after` takes `IntoValue<Option<NodeRef>>`, a value or a tracked closure, read under the layer root's tracker. It updates in place, with no remount. Each time Tab order is built, the target resolves to the first live carrier anywhere in the frame (D132).

It falls back to "after the declarer's subtree" when the target is:
- `None`;
- without a live carrier;
- inside its own layer;
- below the top modal floor.

D138 covers cycles: every layer on a target cycle falls back, so none keeps its target, and the result is order-independent. The build is near-linear (union-find), with no allocation in a steady frame.

Read:
- `docs/m10/tab-after-ref-brief.md`;
- `docs/m10/tab-after-ref-r1-report.md`;
- `docs/research-2026-11-30-tab-after-ref.md`;
- ADR-0024.

The diff covers:
- `git diff -- crates/gui/src/element.rs crates/gui/src/layer.rs crates/gui/src/focus.rs crates/gui/src/layout/frame.rs crates/gui/src/component.rs crates/gui/src/layout/write.rs crates/gui/src/layout/binding.rs crates/gui/tests/layers.rs`;
- in `crates/gui/src/layout/mod.rs`, only the three TAB-AFTER-REF hunks: `Extra::tab_binding`, its initializer, and the held Tab target in `held_values`;
- `crates/gui/tests/tab_after.rs`.

Acceptance: `cargo test --locked -p primitives --test menus a_viewport_shows_the_open_panel_and_its_tab_stops_follow_the_trigger`, plain and cold.

## IMPORTANT findings

Any of these is IMPORTANT:
- Tab or Shift+Tab skips a stop, visits one twice, or enters a layer at the wrong place when a live target exists.
- A layer's stops become unreachable.
- An outcome that depends on declaration, signal-write or stack order (class 4), including in cycles.
- A stale carrier or replaced node is used (classes 3, 8, 19).
- A tracked closure that is not re-run when its input changes (class 10), or a remount or new layer id on a target change.
- A panic in the closure that loses the last good target or the engine state (class 1).
- Allocation in a steady frame, or cost worse than near-linear in layers (class 13).
- A referee or generator that shares the live path (class 11).
- Modal floor bypass: Tab escapes a modal through a target.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/gui/tests/qa_tabafter_<tag>.rs` (Claude may use `repro_`). Run it with `cargo test --locked -p gui --test qa_tabafter_<tag>`, plain and with GUI_COLD_CHECK=1, then DELETE it.

A finding with no run is at most PLAUSIBLE.

## Allowed runs

Plain and cold:
- `cargo test --locked -p gui --test tab_after --test layers --test layers_alloc --test focus_chain`
- the acceptance test above

If the shared tree does not build because of another task's files, say so and review by reading.

## Output

Write `docs/m10/tab-after-ref-r1-<tag>.md` (Claude: return the text) with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
