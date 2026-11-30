You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time:
- FOCUS-CHAIN: focus.rs.
- PORT-overlay: primitives and shadcn overlay files, including dialog.rs and overlays.rs.
- PORT-menu: menu files.

Their failures are not this review's to judge.

## Task

LAYER-POLICY (D134, issue 181). `Div::layer` takes a fixed `Layer` or a tracked closure. A policy change updates the mounted layer in place, with no remount:
- modal;
- dismiss policy;
- focus scope;
- cancel and opener.

Read:
- docs/m10/layer-policy-brief.md (the contract);
- docs/m10/layer-policy-r1-report.md;
- docs/research-2026-11-30-layer-policy.md, if present;
- ADR-0024 and ADR-0021.

Review the diff: `git diff -- crates/gui/src/element.rs crates/gui/src/layer.rs crates/gui/src/access.rs crates/gui/src/layout/referee/tests.rs`, plus any other gui files the LAYER-POLICY claim lists (`python3 .claude/guard/guard.py status`) and `crates/gui/tests/layer_policy.rs`.

## Claims to check

Across toggles, every one of these holds, plain and cold:
- The same node id, layer id and stack path.
- Focus is kept.
- 0 setups, 0 unmounts and 0 bindings.
- The a11y modal flag follows the policy.
- The page root is hidden to assistive tech while modal (ADR-0024).
- Escape and outside-press dismissal follow the policy.
- Hit testing and the inert region follow modality.
- The focus trap turns on and off.
- A panic in the policy closure holds the previous policy and is reported once.
- A disposed owner's late evaluation is dropped.
- A toggle touches at most 2 frame and a11y entries, at any page size.
- The generator's untracked-read variant is caught.

## IMPORTANT findings

These count as IMPORTANT:
- Any claim above that breaks.
- A focus trap left behind after modal turns off.
- Focus moved by a toggle.
- A dismiss fired or lost wrongly.
- A stale hit-test or inert region.
- An a11y delta that misses or over-sends.
- A policy closure that reads state and is not re-run when that state changes (class 10).
- Nesting under show, each or another layer (class 7).
- A referee that shares the live path (class 11).
- Per-toggle cost that grows with page size (class 13).

## Evidence

Every IMPORTANT finding needs all of:
- the code path, as file:line;
- a check test, given in full;
- its run output, pasted.

To run a check test, create ONE file, `crates/gui/tests/qa_layerpolicy_<tag>.rs` (tag: `codex` or `claude`). Run it with `cargo test --locked -p gui --test qa_layerpolicy_<tag>`, plain and with GUI_COLD_CHECK=1, then DELETE it. Edit only with Write/Edit.

A finding with no run is at most PLAUSIBLE.

## What you may run (plain and cold)

- `cargo test --locked -p gui --test layer_policy --test relocate --test k4green_identity`
- `cargo test --locked -p gui --lib layout::referee`
- `cargo test --locked -p primitives --test overlays`

Do not run the workspace suite.

## Output

Write docs/m10/layer-policy-r1-<tag>.md. (Claude: if you cannot write it, return the text instead.) Include:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes probed;
- confirmation that the check test file is deleted.

Be concise.
