You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time:
- PRESENCE-EXIT: component.rs, control.rs, presence.rs, motion.rs, app.rs, turn.rs
- LAY-OVERFLOW: layout/engine
- PORT-base: shadcn/src, primitives

Their failures are not this review's to judge.

## Task

RELOCATE (D130, issue 154): `Positioning::InFlow`. A `deferred` or `deferred_at` node moves between normal flow and a layer while it stays mounted.

Read:
- docs/m10/relocate-brief.md, the contract;
- ADR-0037 §3 and D132, for NodeRef rules;
- docs/m10/relocate-r1-report.md;
- docs/research-2026-11-30-relocate.md.

POPFIX is already committed (703ee926). Placement within a layer is a tracked read (`layout/binding.rs`).

Diff: `git diff -- crates/gui/src/element.rs crates/gui/src/placement.rs crates/gui/src/layout/write.rs crates/gui/src/layout/layers.rs crates/gui/src/layout/mod.rs crates/gui/src/layout/patch.rs crates/gui/src/layout/referee.rs crates/gui/src/layout/referee/tests.rs crates/gui/src/access.rs crates/gui/tests/components.rs`, plus `crates/gui/tests/relocate.rs`. The one-line `sample(.., held_by.is_some())` at patch.rs:751 belongs to PRESENCE-EXIT. components.rs also carries PORT-rest's reviewed port.

## Claims

Every claim holds across every flip, plain and cold:
- The same node id, AccessKit id, NodeRef, ScrollHandle offset, focus and layer id.
- Zero setups, unmounts and bindings.
- Entering a layer registers its focus scope and dismiss entry. Returning to flow removes them, fires no dismiss and plays no exit presence, because a flip is not a close.
- The mode is a tracked read, so a flip driven only by the bound value works in both directions (class 10).
- Nesting (class 7): as a component root, inside show, each or dynamic_view, inside another layer, under a hidden ancestor, and a deferred_at inside in-flow content.
- The generator flips membership, and its referee judges each step against a cold build.

## What counts as IMPORTANT

- Any claim above broken.
- A sibling's geometry wrong after a flip.
- A stale layer, hit-test or paint order.
- A focus trap left behind.
- A dismiss fired by a flip.
- A layer id reallocated.
- A panic in a bound mode closure leaving state inconsistent (class 1).
- A referee that shares the live path (class 11).
- Per-flip cost growing with sibling count (class 13).

## Evidence

Every IMPORTANT finding needs all of:
- the code path as file:line;
- a check test, given in full;
- its run output, pasted.

To run a check test, create ONE file `crates/gui/tests/qa_relocate_<tag>.rs` (tag `codex` or `claude`). Run it with `cargo test --locked -p gui --test qa_relocate_<tag>`, plain and with GUI_COLD_CHECK=1, then DELETE it. Edit only with Write/Edit.

A finding without a run is at most PLAUSIBLE. A legacy-only finding is OUT-OF-SCOPE ("bridge, K8").

## You may run, plain and cold

- `cargo test --locked -p gui --test relocate --test components --test k4green_identity`
- `cargo test --locked -p gui --lib layout::referee`
- `cargo test -q --release --locked -p gui --test components content_moved_onto_a_layer_and_back_keeps_its_instances -- --nocapture --test-threads=1`

Do not run the workspace suite.

## Output

Write docs/m10/relocate-r1-<tag>.md (Claude: return the text instead if you cannot write). It contains:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes probed;
- confirmation that the check test file is deleted.

Be concise.
